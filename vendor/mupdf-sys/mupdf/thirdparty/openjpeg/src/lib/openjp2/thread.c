/*
 * The copyright in this software is being made available under the 2-clauses
 * BSD License, included below. This software may be subject to other third
 * party and contributor rights, including patent rights, and no such rights
 * are granted under this license.
 *
 * Copyright (c) 2016, Even Rouault
 * All rights reserved.
 *
 * Redistribution and use in source and binary forms, with or without
 * modification, are permitted provided that the following conditions
 * are met:
 * 1. Redistributions of source code must retain the above copyright
 *    notice, this list of conditions and the following disclaimer.
 * 2. Redistributions in binary form must reproduce the above copyright
 *    notice, this list of conditions and the following disclaimer in the
 *    documentation and/or other materials provided with the distribution.
 *
 * THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS `AS IS'
 * AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
 * IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
 * ARE DISCLAIMED.  IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
 * LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
 * CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
 * SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
 * INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
 * CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
 * ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 * POSSIBILITY OF SUCH DAMAGE.
 */

#define WIN32_LEAN_AND_MEAN
#include <windows.h>

#include "opj_includes.h"
#include "mupdf/fitz/share-jobs.h"

OPJ_BOOL OPJ_CALLCONV opj_has_thread_support(void)
{
    return OPJ_TRUE;
}

int OPJ_CALLCONV opj_get_num_cpus(void)
{
    return fz_share_jobs_width();
}

struct opj_mutex_t {
    SRWLOCK lock;
};

opj_mutex_t* opj_mutex_create(void)
{
    /* All zeros is a lock that nobody holds. */
    return (opj_mutex_t*) opj_calloc(1U, sizeof(opj_mutex_t));
}

void opj_mutex_lock(opj_mutex_t* mutex)
{
    AcquireSRWLockExclusive(&mutex->lock);
}

void opj_mutex_unlock(opj_mutex_t* mutex)
{
    ReleaseSRWLockExclusive(&mutex->lock);
}

void opj_mutex_destroy(opj_mutex_t* mutex)
{
    opj_free(mutex);
}


typedef struct {
    int key;
    void* value;
    opj_tls_free_func opj_free_func;
} opj_tls_key_val_t;

struct opj_tls_t {
    opj_tls_key_val_t* key_val;
    int                key_val_count;
};

static opj_tls_t* opj_tls_new(void)
{
    return (opj_tls_t*) opj_calloc(1, sizeof(opj_tls_t));
}

static void opj_tls_destroy(opj_tls_t* tls)
{
    int i;
    if (!tls) {
        return;
    }
    for (i = 0; i < tls->key_val_count; i++) {
        if (tls->key_val[i].opj_free_func) {
            tls->key_val[i].opj_free_func(tls->key_val[i].value);
        }
    }
    opj_free(tls->key_val);
    opj_free(tls);
}

void* opj_tls_get(opj_tls_t* tls, int key)
{
    int i;
    for (i = 0; i < tls->key_val_count; i++) {
        if (tls->key_val[i].key == key) {
            return tls->key_val[i].value;
        }
    }
    return NULL;
}

OPJ_BOOL opj_tls_set(opj_tls_t* tls, int key, void* value,
                     opj_tls_free_func opj_free_func)
{
    opj_tls_key_val_t* new_key_val;
    int i;

    if (tls->key_val_count == INT_MAX) {
        return OPJ_FALSE;
    }
    for (i = 0; i < tls->key_val_count; i++) {
        if (tls->key_val[i].key == key) {
            if (tls->key_val[i].opj_free_func) {
                tls->key_val[i].opj_free_func(tls->key_val[i].value);
            }
            tls->key_val[i].value = value;
            tls->key_val[i].opj_free_func = opj_free_func;
            return OPJ_TRUE;
        }
    }
    new_key_val = (opj_tls_key_val_t*) opj_realloc(tls->key_val,
                  ((size_t)tls->key_val_count + 1U) * sizeof(opj_tls_key_val_t));
    if (!new_key_val) {
        return OPJ_FALSE;
    }
    tls->key_val = new_key_val;
    new_key_val[tls->key_val_count].key = key;
    new_key_val[tls->key_val_count].value = value;
    new_key_val[tls->key_val_count].opj_free_func = opj_free_func;
    tls->key_val_count ++;
    return OPJ_TRUE;
}


/* Cove: the pool has no threads of its own. Jobs are collected and then shared
 * out over the threads the system keeps ready, the waiting one included.
 * Waking a thread for each job took longer than most jobs. */
typedef struct {
    opj_job_fn           job_fn;
    void                *user_data;
} opj_worker_thread_job_t;

struct opj_thread_pool_t {
    int                      thread_count;
    opj_tls_t              **tls; /* one for each thread */
    opj_worker_thread_job_t *jobs;
    size_t                   job_count, job_max;
};

opj_thread_pool_t* opj_thread_pool_create(int num_threads)
{
    opj_thread_pool_t* tp = (opj_thread_pool_t*) opj_calloc(1, sizeof(*tp));
    int i;

    if (!tp) {
        return NULL;
    }
    tp->thread_count = num_threads > 0 ? num_threads : 0;
    tp->tls = (opj_tls_t**) opj_calloc((size_t)tp->thread_count + 1, sizeof(*tp->tls));
    for (i = 0; tp->tls && (i == 0 || i < tp->thread_count); i++) {
        if (!(tp->tls[i] = opj_tls_new())) {
            break;
        }
    }
    if (!tp->tls || i == 0 || i < tp->thread_count) {
        opj_thread_pool_destroy(tp);
        return NULL;
    }
    return tp;
}

OPJ_BOOL opj_thread_pool_submit_job(opj_thread_pool_t* tp,
                                    opj_job_fn job_fn,
                                    void* user_data)
{
    if (tp->thread_count == 0) {
        job_fn(user_data, tp->tls[0]);
        return OPJ_TRUE;
    }
    /* Cove: a picture may have millions of blocks, and each waits with its data. */
    if (tp->job_count == 4096) {
        opj_thread_pool_wait_completion(tp, 0);
    }
    if (tp->job_count == tp->job_max) {
        size_t max = tp->job_max ? tp->job_max * 2 : 64;
        opj_worker_thread_job_t *jobs = (opj_worker_thread_job_t*) opj_realloc(tp->jobs, max * sizeof(*jobs));
        if (!jobs) {
            /* No room to keep the job, so do all of them now. */
            opj_thread_pool_wait_completion(tp, 0);
            job_fn(user_data, tp->tls[0]);
            return OPJ_TRUE;
        }
        tp->jobs = jobs;
        tp->job_max = max;
    }
    tp->jobs[tp->job_count].job_fn = job_fn;
    tp->jobs[tp->job_count++].user_data = user_data;
    return OPJ_TRUE;
}

/* What one thread does: jobs until none are left. */
typedef struct {
    opj_thread_pool_t *tp;
    volatile LONG64    next;
} opj_shared_jobs_t;

static void opj_thread_pool_run(void* arg, size_t thread)
{
    opj_shared_jobs_t *shared = (opj_shared_jobs_t*) arg;
    opj_thread_pool_t *tp = shared->tp;
    size_t k;

    while ((k = (size_t)InterlockedIncrement64(&shared->next) - 1) < tp->job_count) {
        tp->jobs[k].job_fn(tp->jobs[k].user_data, tp->tls[thread]);
    }
}

void opj_thread_pool_wait_completion(opj_thread_pool_t* tp,
                                     int max_remaining_jobs)
{
    opj_shared_jobs_t shared = { tp, 0 };
    size_t threads = (size_t)tp->thread_count;

    (void)max_remaining_jobs; /* None ever remain. */
    if (tp->job_count == 0) {
        return;
    }
    fz_share_jobs(tp->job_count < threads ? tp->job_count : threads, opj_thread_pool_run, &shared);
    tp->job_count = 0;
}

int opj_thread_pool_get_thread_count(opj_thread_pool_t* tp)
{
    return tp->thread_count;
}

void opj_thread_pool_destroy(opj_thread_pool_t* tp)
{
    int i;

    if (!tp) {
        return;
    }
    if (tp->tls) {
        opj_thread_pool_wait_completion(tp, 0);
        for (i = 0; i <= tp->thread_count; i++) {
            opj_tls_destroy(tp->tls[i]);
        }
    }
    opj_free(tp->tls);
    opj_free(tp->jobs);
    opj_free(tp);
}
