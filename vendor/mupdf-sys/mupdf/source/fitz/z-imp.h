// Copyright (C) 2004-2021 Artifex Software, Inc.
//
// This file is part of MuPDF.
//
// MuPDF is free software: you can redistribute it and/or modify it under the
// terms of the GNU Affero General Public License as published by the Free
// Software Foundation, either version 3 of the License, or (at your option)
// any later version.
//
// MuPDF is distributed in the hope that it will be useful, but WITHOUT ANY
// WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS
// FOR A PARTICULAR PURPOSE. See the GNU Affero General Public License for more
// details.
//
// You should have received a copy of the GNU Affero General Public License
// along with MuPDF. If not, see <https://www.gnu.org/licenses/agpl-3.0.en.html>
//
// Alternative licensing terms are available from the licensor.
// For commercial licensing, see <https://www.artifex.com/> or contact
// Artifex Software, Inc., 39 Mesa Street, Suite 108A, San Francisco,
// CA 94129, USA, for further information.

#ifndef FITZ_Z_IMP_H
#define FITZ_Z_IMP_H

#include <zlib.h>

void *fz_zlib_alloc(void *ctx, unsigned int items, unsigned int size);
void fz_zlib_free(void *ctx, void *ptr);

/* Cove: the zlib written in Rust unpacks (src/flate.rs), the one here only
 * packs. */
int fz_inflate_init(z_streamp stream, int window_bits, const char *version, int size);
int fz_inflate_validate(z_streamp stream, int check);
int fz_inflate(z_streamp stream, int flush);
int fz_inflate_end(z_streamp stream);

#undef inflateInit
#undef inflateInit2
#define inflateInit(stream) inflateInit2(stream, MAX_WBITS)
#define inflateInit2(stream, bits) fz_inflate_init(stream, bits, ZLIB_VERSION, (int)sizeof(z_stream))
#define inflateValidate fz_inflate_validate
#define inflate fz_inflate
#define inflateEnd fz_inflate_end

#endif
