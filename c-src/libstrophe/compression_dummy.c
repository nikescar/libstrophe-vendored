/* SPDX-License-Identifier: MIT */
/* compression_dummy.c
** strophe XMPP client library -- Dummy Compression
**
** Copyright (C) 2024 Steffen Jaeckel <jaeckel-floss@eyet-services.de>
**
**  This software is provided AS-IS with no warranty, either express
**  or implied.
**
**  This program is licensed under the MIT License.
*/

/** @file
 *  Dummy Compression.
 */
#ifndef _WIN32
#include <strings.h>
#else
#include <string.h>
#define strcasecmp  _stricmp
#define strncasecmp _strnicmp
#endif
#include <errno.h>

#include "common.h"

int compression_init(xmpp_conn_t *conn)
{
    conn->compression.supported = 0;
    return -1;
}

void compression_free(xmpp_conn_t *conn)
{
    UNUSED(conn);
}

void compression_handle_feature_children(xmpp_conn_t *conn, const char *text)
{
    UNUSED(text);
    conn->compression.supported = 0;
}
