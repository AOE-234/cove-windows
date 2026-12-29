//! No block of memory that a file asks MuPDF for may be larger than Cove can
//! have, but a whole file that is saved may (see `vendor/PATCHES.md`). Nothing
//! here writes to the large blocks, so Windows only promises them.

#![allow(clippy::disallowed_methods, reason = "Only disposable test files")]
#![allow(
    unsafe_code,
    reason = "Calls raw mupdf-sys C APIs that Cove reaches only through PDFs"
)]

mod common;

use std::ptr::null_mut;

use common::nested_form_fixture;
use mupdf_sys::{
    fz_context, fz_drop_buffer, fz_drop_context, fz_drop_stream, fz_free, fz_malloc_no_throw,
    fz_open_memory, fz_realloc_no_throw, fz_resize_buffer, mupdf_new_base_context,
    mupdf_new_buffer, mupdf_pdf_write_document, pdf_default_write_options, pdf_drop_document,
    pdf_open_document_with_stream,
};

const MB: usize = 1 << 20;
const GB: usize = 1 << 30;

fn with_context(work: impl FnOnce(*mut fz_context)) {
    // SAFETY: the context is dropped on the thread that made it.
    unsafe {
        let ctx = mupdf_new_base_context();
        assert!(!ctx.is_null());
        work(ctx);
        fz_drop_context(ctx);
    }
}

#[test]
fn a_block_of_four_gigabytes_is_refused() {
    with_context(|ctx| {
        // SAFETY: neither call throws, and each block is freed once.
        unsafe {
            for size in [4 * GB, 5 * GB, usize::MAX / 2] {
                assert!(fz_malloc_no_throw(ctx, size).is_null(), "{size}");
            }
            let block = fz_malloc_no_throw(ctx, GB);
            assert!(!block.is_null());
            block.cast::<u8>().write(7);
            // What cannot grow stays as it is.
            assert!(fz_realloc_no_throw(ctx, block, 4 * GB).is_null());
            assert_eq!(block.cast::<u8>().read(), 7);
            let smaller = fz_realloc_no_throw(ctx, block, 100 * MB);
            assert!(!smaller.is_null());
            fz_free(ctx, smaller);
        }
    });
}

#[test]
fn a_whole_file_may_be_larger() {
    let bytes = nested_form_fixture();
    with_context(|ctx| {
        let mut error = null_mut();
        // SAFETY: the document reads `bytes`, which outlive it, and everything is
        // dropped on the thread that made it.
        unsafe {
            let read = mupdf_new_buffer(ctx, 5 * GB, &raw mut error);
            assert!(error.is_null() && !read.is_null());
            assert_eq!((*read).cap, 5 * GB);
            fz_drop_buffer(ctx, read);

            let file = fz_open_memory(ctx, bytes.as_ptr(), bytes.len());
            let document = pdf_open_document_with_stream(ctx, file);
            let options = pdf_default_write_options;
            let saved = mupdf_pdf_write_document(ctx, document, options, &raw mut error);
            assert!(error.is_null() && !saved.is_null());
            assert!((*saved).len > 500);
            fz_resize_buffer(ctx, saved, 5 * GB);
            assert_eq!((*saved).cap, 5 * GB);
            fz_drop_buffer(ctx, saved);
            pdf_drop_document(ctx, document);
            fz_drop_stream(ctx, file);
        }
    });
}
