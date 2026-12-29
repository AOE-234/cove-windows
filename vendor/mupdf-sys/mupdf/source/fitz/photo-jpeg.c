/* Cove: reads an ordinary JPEG photo straight into the dots that are shown. It
 * does not use MuPDF, only libjpeg-turbo and the second thread that
 * filter-dct-rows.c lends it. */

#define WIN32_LEAN_AND_MEAN
#include <windows.h> /* first, as jpeglib.h asks whether it is there */

#include <setjmp.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define JPEG_INTERNALS
#include <jpeglib.h>
#include <jmemsys.h>
#include "jmemcust.h"

#include "filter-dct-rows.h"

struct photo
{
	struct jpeg_decompress_struct cinfo;
	struct jpeg_error_mgr err;
	struct jpeg_source_mgr src;
	jpeg_cust_mem_data memory;
	fz_dct_rows *rows;
	jmp_buf refused;
	int whole;
};

static void *
get_memory(j_common_ptr cinfo, size_t size)
{
	return malloc(size);
}

static void
free_memory(j_common_ptr cinfo, void *p, size_t size)
{
	free(p);
}

static void
refuse(j_common_ptr cinfo)
{
	struct photo *photo = GET_CUST_MEM_DATA(cinfo)->priv;
	longjmp(photo->refused, 1);
}

static void
count_damage(j_common_ptr cinfo, int level)
{
	if (level < 0)
		cinfo->err->num_warnings++;
}

static void
nothing_to_do(j_decompress_ptr cinfo)
{
}

static boolean
data_ends(j_decompress_ptr cinfo)
{
	static const JOCTET end[] = { 0xFF, JPEG_EOI };
	cinfo->err->num_warnings++;
	cinfo->src->next_input_byte = end;
	cinfo->src->bytes_in_buffer = sizeof end;
	return TRUE;
}

static void
skip_data(j_decompress_ptr cinfo, long count)
{
	if (count > 0 && (size_t)count > cinfo->src->bytes_in_buffer)
		data_ends(cinfo);
	else if (count > 0)
	{
		cinfo->src->next_input_byte += count;
		cinfo->src->bytes_in_buffer -= count;
	}
}

/* Gray, or color that every reader takes to be packed as cameras do. */
static int
is_ordinary(j_decompress_ptr cinfo)
{
	jpeg_component_info *comp = cinfo->comp_info;

	if (cinfo->data_precision != 8 || cinfo->progressive_mode || cinfo->arith_code ||
		cinfo->master->lossless || jpeg_has_multiple_scans(cinfo))
		return 0;
	if (cinfo->num_components == 1)
		return cinfo->jpeg_color_space == JCS_GRAYSCALE;
	return cinfo->num_components == 3 && cinfo->jpeg_color_space == JCS_YCbCr &&
		(cinfo->saw_Adobe_marker ? cinfo->Adobe_transform == 1 :
			comp[0].component_id == 1 && comp[1].component_id == 2 && comp[2].component_id == 3) &&
		comp[0].h_samp_factor <= 2 && comp[0].v_samp_factor <= 2 &&
		comp[1].h_samp_factor == 1 && comp[1].v_samp_factor == 1 &&
		comp[2].h_samp_factor == 1 && comp[2].v_samp_factor == 1;
}

/* Apart from its caller, whose `photo` keeps its values when a fault jumps back here. */
static void
read_dots(struct photo *photo, unsigned int w, unsigned int h, unsigned char *dots)
{
	j_decompress_ptr cinfo = &photo->cinfo;

	if (setjmp(photo->refused))
		return;
	jpeg_create_decompress(cinfo);
	cinfo->src = &photo->src;
	jpeg_read_header(cinfo, TRUE);
	if (!is_ordinary(cinfo) || cinfo->image_width != w || cinfo->image_height != h)
		return;
	cinfo->out_color_space = JCS_EXT_RGBA;
	jpeg_start_decompress(cinfo);
	photo->rows = fz_new_dct_rows(cinfo);
	while (cinfo->output_scanline < h)
	{
		JSAMPROW rows[16];
		unsigned int i, n = h - cinfo->output_scanline;
		if (n > 16)
			n = 16;
		for (i = 0; i < n; i++)
			rows[i] = dots + (size_t)w * 4 * (cinfo->output_scanline + i);
		jpeg_read_scanlines(cinfo, rows, n);
	}
	photo->whole = photo->err.num_warnings + fz_dct_rows_damage(photo->rows) == 0;
}

int
fz_cove_read_photo(const unsigned char *data, size_t len, unsigned int w, unsigned int h, unsigned char *dots)
{
	struct photo photo;
	j_decompress_ptr cinfo = &photo.cinfo;

	memset(&photo, 0, sizeof photo);
	cinfo->err = jpeg_std_error(&photo.err);
	photo.err.error_exit = refuse;
	photo.err.emit_message = count_damage;
	if (!jpeg_cust_mem_init(&photo.memory, &photo, NULL, NULL, NULL,
			get_memory, free_memory, get_memory, free_memory, NULL))
		return 0;
	cinfo->client_data = &photo.memory;
	photo.src.init_source = photo.src.term_source = nothing_to_do;
	photo.src.fill_input_buffer = data_ends;
	photo.src.skip_input_data = skip_data;
	photo.src.resync_to_restart = jpeg_resync_to_restart;
	photo.src.next_input_byte = data;
	photo.src.bytes_in_buffer = len;

	read_dots(&photo, w, h, dots);
	fz_drop_dct_rows(cinfo, photo.rows);
	jpeg_destroy_decompress(cinfo);
	return photo.whole;
}
