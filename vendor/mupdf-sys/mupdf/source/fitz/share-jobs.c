#define WIN32_LEAN_AND_MEAN
#include <windows.h>

#include "mupdf/fitz/share-jobs.h"

#define MOST_THREADS 16

struct jobs
{
	void (*job)(void *arg, size_t i);
	void *arg;
	size_t count;
	volatile LONG64 next;
};

static void
take_jobs(struct jobs *jobs)
{
	size_t i;
	while ((i = (size_t)InterlockedIncrement64(&jobs->next) - 1) < jobs->count)
		jobs->job(jobs->arg, i);
}

static VOID CALLBACK
help(PTP_CALLBACK_INSTANCE instance, PVOID jobs, PTP_WORK work)
{
	take_jobs(jobs);
}

int
fz_share_jobs_width(void)
{
	SYSTEM_INFO info;
	GetSystemInfo(&info);
	return info.dwNumberOfProcessors < MOST_THREADS ? (int)info.dwNumberOfProcessors : MOST_THREADS;
}

/* Nobody waits for a helper to begin: this thread takes jobs too, and helpers
 * that have not begun when none are left are called off. */
void
fz_share_jobs(size_t count, void (*job)(void *arg, size_t i), void *arg)
{
	struct jobs jobs = { job, arg, count, 0 };
	size_t helpers = (size_t)fz_share_jobs_width();
	PTP_WORK work = NULL;

	if (helpers > count)
		helpers = count;
	if (helpers > 1)
		work = CreateThreadpoolWork(help, &jobs, NULL);
	if (work)
		while (--helpers > 0)
			SubmitThreadpoolWork(work);
	take_jobs(&jobs);
	if (work)
	{
		WaitForThreadpoolWorkCallbacks(work, TRUE);
		CloseThreadpoolWork(work);
	}
}
