#ifndef PDF_COVE_H
#define PDF_COVE_H

/* Cove: what the files here share and MuPDF's own headers do not have. */

/* pdf_dict_get_inheritable for a page. */
pdf_obj *pdf_cove_page_get_inheritable(fz_context *ctx, pdf_page *page, pdf_obj *key);

/* Adds the entries of a new dictionary as they are read. After the last one,
 * pdf_cove_dict_added makes it what pdf_dict_put would have. */
void pdf_cove_dict_add(fz_context *ctx, pdf_obj *dict, pdf_obj *key, pdf_obj *val);
void pdf_cove_dict_added(fz_context *ctx, pdf_obj *dict);

/* Marks an object on a walk, and says whether it was marked before. The first
 * call makes the marks. */
int pdf_walked_before(fz_context *ctx, pdf_document *doc, pdf_mark_bits **marks, pdf_obj *obj);

#endif
