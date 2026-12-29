#ifndef MUPDF_FITZ_SHARE_JOBS_H
#define MUPDF_FITZ_SHARE_JOBS_H

#include <stddef.h>

/* Cove: calls job(arg, i) once for each i below count, on the threads that
 * Windows keeps ready and on this one, and returns when all are done. */
void fz_share_jobs(size_t count, void (*job)(void *arg, size_t i), void *arg);

/* How many calls can run at the same time. */
int fz_share_jobs_width(void);

#endif
