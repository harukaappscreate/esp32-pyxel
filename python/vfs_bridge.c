// Files of MicroPython for Pyxel's Rust core. (After pyxel-tab5's file of the
// same name, which does this through ESP-IDF's VFS.)
//
// Rust opens files with open/read/lseek/fstat; sys.c passes everything below
// "/mp" on to here. "/mp/rom/game/res.pyxres" is MicroPython's
// "/rom/game/res.pyxres".
//
// Copyright (c) 2026 haruka_apps. MIT License.
#include <errno.h>
#include <stdio.h>
#include <fcntl.h>
#include <string.h>
#include <sys/stat.h>

#include "py/runtime.h"
#include "py/stream.h"
#include "py/objstr.h"
#include "extmod/vfs.h"

#define BRIDGE_FILES 8

MP_REGISTER_ROOT_POINTER(mp_obj_t pyxel_vfs_files[8]);
#define FILES (MP_STATE_VM(pyxel_vfs_files))

static int exc_errno(mp_obj_t exc) {
    if (mp_obj_is_subclass_fast(MP_OBJ_FROM_PTR(mp_obj_get_type(exc)), MP_OBJ_FROM_PTR(&mp_type_OSError))) {
        mp_obj_t args = mp_obj_exception_get_value(exc);
        if (mp_obj_is_small_int(args)) {
            return MP_OBJ_SMALL_INT_VALUE(args);
        }
    }
    return EIO;
}

static mp_obj_t file_of(int fd) {
    if (fd < 0 || fd >= BRIDGE_FILES || FILES[fd] == MP_OBJ_NULL) {
        return MP_OBJ_NULL;
    }
    return FILES[fd];
}

int mpy_open(const char *path, int flags, int mode) {
    (void)mode;
    int fd = -1;
    for (int i = 0; i < BRIDGE_FILES; i++) {
        if (FILES[i] == MP_OBJ_NULL) {
            fd = i;
            break;
        }
    }
    if (fd < 0) {
        errno = ENFILE;
        return -1;
    }
    const char *m = "rb";
    int acc = flags & O_ACCMODE;
    if (acc != O_RDONLY) {
        if (flags & O_APPEND) {
            m = "ab";
        } else if (flags & O_TRUNC) {
            m = (acc == O_RDWR) ? "w+b" : "wb";
        } else {
            m = "r+b";
        }
    }
    nlr_buf_t nlr;
    if (nlr_push(&nlr) == 0) {
        mp_obj_t args[2] = { mp_obj_new_str_from_cstr(path), mp_obj_new_str_from_cstr(m) };
        mp_map_t kw;
        mp_map_init(&kw, 0);
        FILES[fd] = mp_vfs_open(2, args, &kw);
        nlr_pop();
        return fd;
    } else {
        errno = exc_errno(MP_OBJ_FROM_PTR(nlr.ret_val));
        return -1;
    }
}

ssize_t mpy_read(int fd, void *dst, size_t size) {
    mp_obj_t f = file_of(fd);
    if (f == MP_OBJ_NULL) {
        errno = EBADF;
        return -1;
    }
    int err = 0;
    mp_uint_t n = mp_stream_rw(f, dst, size, &err, MP_STREAM_RW_READ);
    if (err && n == 0) {
        errno = err;
        return -1;
    }
    return (ssize_t)n;
}

ssize_t mpy_write(int fd, const void *src, size_t size) {
    mp_obj_t f = file_of(fd);
    if (f == MP_OBJ_NULL) {
        errno = EBADF;
        return -1;
    }
    int err = 0;
    mp_uint_t n = mp_stream_rw(f, (void *)src, size, &err, MP_STREAM_RW_WRITE);
    if (err && n == 0) {
        errno = err;
        return -1;
    }
    return (ssize_t)n;
}

off_t mpy_lseek(int fd, off_t off, int whence) {
    mp_obj_t f = file_of(fd);
    if (f == MP_OBJ_NULL) {
        errno = EBADF;
        return -1;
    }
    int err = 0;
    mp_off_t r = mp_stream_seek(f, off, whence, &err);
    if (r == (mp_off_t)-1) {
        errno = err ? err : EINVAL;
        return -1;
    }
    return (off_t)r;
}

int mpy_close(int fd) {
    mp_obj_t f = file_of(fd);
    if (f == MP_OBJ_NULL) {
        errno = EBADF;
        return -1;
    }
    FILES[fd] = MP_OBJ_NULL;
    nlr_buf_t nlr;
    if (nlr_push(&nlr) == 0) {
        mp_stream_close(f);
        nlr_pop();
        return 0;
    }
    errno = EIO;
    return -1;
}

int mpy_fstat(int fd, struct stat *st) {
    mp_obj_t f = file_of(fd);
    if (f == MP_OBJ_NULL) {
        errno = EBADF;
        return -1;
    }
    int err = 0;
    mp_off_t cur = mp_stream_seek(f, 0, SEEK_CUR, &err);
    mp_off_t end = mp_stream_seek(f, 0, SEEK_END, &err);
    mp_stream_seek(f, cur, SEEK_SET, &err);
    memset(st, 0, sizeof(*st));
    st->st_mode = S_IFREG | 0666;
    st->st_size = end < 0 ? 0 : end;
    return 0;
}

int mpy_stat(const char *path, struct stat *st) {
    nlr_buf_t nlr;
    if (nlr_push(&nlr) == 0) {
        mp_obj_t t = mp_vfs_stat(mp_obj_new_str_from_cstr(path));
        size_t n;
        mp_obj_t *items;
        mp_obj_get_array(t, &n, &items);
        memset(st, 0, sizeof(*st));
        mp_int_t mode = n > 0 ? mp_obj_get_int(items[0]) : 0;
        st->st_mode = (mode & 0x4000) ? (S_IFDIR | 0777) : (S_IFREG | 0666);
        st->st_size = n > 6 ? mp_obj_get_int(items[6]) : 0;
        nlr_pop();
        return 0;
    } else {
        errno = exc_errno(MP_OBJ_FROM_PTR(nlr.ret_val));
        return -1;
    }
}

void pyxel_vfs_bridge_register(void) {
    static bool done;
    if (done) return;
    for (int i = 0; i < BRIDGE_FILES; i++) FILES[i] = MP_OBJ_NULL;
    done = true;
}
