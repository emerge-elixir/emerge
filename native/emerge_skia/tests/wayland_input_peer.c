/* One-client protocol peer for the opt-in Wayland input test. No display,
 * libinput device, IM daemon or desktop clipboard is needed. stdin is the
 * test driver; stdout reports actual requests made by the renderer. */
#define _GNU_SOURCE
#include "text-input-unstable-v3.h"
#include "xdg-shell.h"
#include <assert.h>
#include <fcntl.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wayland-server.h>
#include <xkbcommon/xkbcommon.h>

typedef struct wl_resource Res;
typedef struct wl_client Client;
static struct wl_display *display;
static Res *surface, *xdg, *top, *keyboard, *ime, *frame, *buffer, *device,
    *source, *pointer, *touch;
static int slider_mode, strip_mode, configured, entered, pasting = -1;
static int resizing;
static uint32_t serial, saved, pointer_enter;
static Res *cursor_surface, *cursor_buffer, *selected_cursor, *shell;
static int default_image;
static int save_before_text;
static void destroy(Client *c, Res *r) { wl_resource_destroy(r); }
static void string(Client *c, Res *r, const char *s) {}
static void number(Client *c, Res *r, uint32_t n) {}
static void pair(Client *c, Res *r, uint32_t a, uint32_t b) {}
static void box(Client *c, Res *r, int x, int y, int w, int h) {}
static Res *child(Client *c, uint32_t id, const struct wl_interface *iface,
                  const void *impl) {
  /* The themed client uses wl_surface.set_buffer_scale (v3). */
  int version =
      iface == &wl_compositor_interface || iface == &wl_surface_interface ? 3
                                                                          : 1;
  Res *r = wl_resource_create(c, iface, version, id);
  assert(r);
  wl_resource_set_implementation(r, impl, NULL, NULL);
  return r;
}
static void focus(void) {
  if (!entered && keyboard && surface && configured) {
    struct wl_array keys = {0};
    wl_keyboard_send_enter(keyboard, wl_display_next_serial(display), surface,
                           &keys);
    entered = 1;
    if (ime)
      zwp_text_input_v3_send_enter(ime, surface);
    puts("FOCUS");
  }
}
/* Report the committed ARGB strip before releasing the client's mapping.
 * '.' includes partially covered pixels; only solid red/blue mark edges. */
static void report_strip(Res *resource) {
  struct wl_shm_buffer *b = wl_shm_buffer_get(resource);
  assert(b && wl_shm_buffer_get_format(b) == WL_SHM_FORMAT_ARGB8888);
  assert(wl_shm_buffer_get_width(b) == 96 && wl_shm_buffer_get_height(b) == 48);
  wl_shm_buffer_begin_access(b);
  const char *data = wl_shm_buffer_get_data(b);
  char strip[49] = {0};
  for (int y = 0; y < 48; y++) {
    uint32_t pixel;
    memcpy(&pixel, data + y * wl_shm_buffer_get_stride(b) + 4, sizeof(pixel));
    strip[y] = pixel == 0xffff0000 ? 'R' : pixel == 0xff0000ff ? 'B' : '.';
  }
  wl_shm_buffer_end_access(b);
  printf("STRIP %s\n", strip);
}
static void configure(int width, int height) {
  struct wl_array states = {0};
  xdg_toplevel_send_configure(top, width, height, &states);
  xdg_surface_send_configure(xdg, wl_display_next_serial(display));
}
static void commit_surface(Client *c, Res *r) {
  if (r != surface) {
    if (r == cursor_surface && cursor_buffer) {
      struct wl_shm_buffer *b = wl_shm_buffer_get(cursor_buffer);
      assert(b);
      wl_shm_buffer_begin_access(b);
      uint32_t pixel;
      memcpy(&pixel, wl_shm_buffer_get_data(b), sizeof(pixel));
      default_image = wl_shm_buffer_get_width(b) == 4 &&
                      wl_shm_buffer_get_height(b) == 4 && pixel == 0xff123456;
      wl_shm_buffer_end_access(b);
      wl_buffer_send_release(cursor_buffer);
      cursor_buffer = NULL;
    }
    return;
  }
  if (!configured && xdg && top) {
    configure(96, 48);
    configured = 1;
  }
  if (frame) {
    wl_callback_send_done(frame, 0);
    wl_resource_destroy(frame);
    frame = NULL;
  }
  if (buffer) {
    if (resizing) {
      struct wl_shm_buffer *b = wl_shm_buffer_get(buffer);
      assert(b);
      printf("SIZE %d %d\n", wl_shm_buffer_get_width(b),
             wl_shm_buffer_get_height(b));
    }
    if (strip_mode)
      report_strip(buffer);
    wl_buffer_send_release(buffer);
    buffer = NULL;
    puts("FRAME");
  }
  focus();
}
static void callback(Client *c, Res *r, uint32_t id) {
  frame = child(c, id, &wl_callback_interface, NULL);
}
static void attach(Client *c, Res *r, Res *b, int x, int y) {
  if (r == surface)
    buffer = b;
  else {
    cursor_surface = r;
    cursor_buffer = b;
    default_image = 0;
  }
}
static void scale(Client *c, Res *r, int32_t n) { assert(n == 1); }
static const struct wl_surface_interface surface_impl = {
    .destroy = destroy,
    .attach = attach,
    .commit = commit_surface,
    .set_buffer_scale = scale,
    .damage = box,
    .frame = callback};
static void make_surface(Client *c, Res *r, uint32_t id) {
  child(c, id, &wl_surface_interface, &surface_impl);
}
static const struct wl_compositor_interface compositor_impl = {
    .create_surface = make_surface};
static const struct xdg_toplevel_interface top_impl = {
    .destroy = destroy, .set_title = string, .set_app_id = string};
static void make_top(Client *c, Res *r, uint32_t id) {
  top = child(c, id, &xdg_toplevel_interface, &top_impl);
}
static const struct xdg_surface_interface xdg_impl = {.destroy = destroy,
                                                      .get_toplevel = make_top,
                                                      .ack_configure = number,
                                                      .set_window_geometry =
                                                          box};
static void make_xdg(Client *c, Res *r, uint32_t id, Res *s) {
  surface = s;
  xdg = child(c, id, &xdg_surface_interface, &xdg_impl);
}
/* A pong orders the probe after requests from preceding pointer events. */
static void pong(Client *c, Res *r, uint32_t serial) {
  puts(default_image && selected_cursor && selected_cursor == cursor_surface
           ? "CURSOR DEFAULT"
           : "CURSOR OTHER");
}
static const struct xdg_wm_base_interface shell_impl = {
    .destroy = destroy, .get_xdg_surface = make_xdg, .pong = pong};
static const struct wl_keyboard_interface key_impl = {.release = destroy};
static void make_keyboard(Client *c, Res *r, uint32_t id) {
  keyboard = child(c, id, &wl_keyboard_interface, &key_impl);
  struct xkb_context *ctx = xkb_context_new(XKB_CONTEXT_NO_FLAGS);
  struct xkb_rule_names rules = {.layout = "us"};
  struct xkb_keymap *map = xkb_keymap_new_from_names(ctx, &rules, 0);
  char *text = xkb_keymap_get_as_string(map, XKB_KEYMAP_FORMAT_TEXT_V1);
  size_t size = strlen(text) + 1;
  int fd = memfd_create("test-keymap", MFD_CLOEXEC);
  assert(fd >= 0 && write(fd, text, size) == (ssize_t)size);
  wl_keyboard_send_keymap(keyboard, WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1, fd, size);
  close(fd);
  free(text);
  xkb_keymap_unref(map);
  xkb_context_unref(ctx);
  focus();
}
static void set_cursor(Client *c, Res *p, uint32_t serial, Res *s, int32_t x,
                       int32_t y) {
  selected_cursor = serial == pointer_enter && x == 2 && y == 1 ? s : NULL;
}
static const struct wl_pointer_interface pointer_impl = {.set_cursor =
                                                             set_cursor};
static void make_pointer(Client *c, Res *r, uint32_t id) {
  pointer = child(c, id, &wl_pointer_interface, &pointer_impl);
  puts("POINTER");
}
static void make_touch(Client *c, Res *r, uint32_t id) {
  touch = child(c, id, &wl_touch_interface, NULL);
  puts("TOUCH");
}
static const struct wl_seat_interface seat_impl = {.get_keyboard =
                                                       make_keyboard,
                                                   .get_pointer = make_pointer,
                                                   .get_touch = make_touch};
static void bind_seat(Client *c, void *data, uint32_t v, uint32_t id) {
  Res *r = child(c, id, &wl_seat_interface, &seat_impl);
  wl_seat_send_capabilities(r, WL_SEAT_CAPABILITY_KEYBOARD |
                                   (slider_mode ? (WL_SEAT_CAPABILITY_POINTER |
                                                   WL_SEAT_CAPABILITY_TOUCH)
                                                : 0));
}
static void enable(Client *c, Res *r) { puts("ENABLE"); }
static void disable(Client *c, Res *r) { puts("DISABLE"); }
static void surround(Client *c, Res *r, const char *s, int a, int b) {
  if (save_before_text) {
    saved = serial;
    save_before_text = 0;
  }
  printf("TEXT %d %d %s\n", a, b, s);
}
static void rect(Client *c, Res *r, int x, int y, int w, int h) {
  printf("RECT %d %d %d %d\n", x, y, w, h);
}
static void commit_ime(Client *c, Res *r) {
  ++serial;
  printf("SERIAL %u\n", serial);
}
static const struct zwp_text_input_v3_interface ime_impl = {
    .destroy = destroy,
    .enable = enable,
    .disable = disable,
    .set_surrounding_text = surround,
    .set_text_change_cause = number,
    .set_content_type = pair,
    .set_cursor_rectangle = rect,
    .commit = commit_ime};
static void make_ime(Client *c, Res *r, uint32_t id, Res *seat) {
  ime = child(c, id, &zwp_text_input_v3_interface, &ime_impl);
  if (entered)
    zwp_text_input_v3_send_enter(ime, surface);
}
static const struct zwp_text_input_manager_v3_interface manager_impl = {
    .destroy = destroy, .get_text_input = make_ime};
static void receive_offer(Client *c, Res *r, const char *mime, int fd) {
  assert(pasting < 0);
  pasting = fd;
  puts("READ");
}
static const struct wl_data_offer_interface offer_impl = {
    .destroy = destroy, .receive = receive_offer};
static const struct wl_data_source_interface source_impl = {.destroy = destroy,
                                                            .offer = string};
static void set_selection(Client *c, Res *r, Res *s, uint32_t key_serial) {
  source = s;
  printf("COPIED %u\n", key_serial);
}
static const struct wl_data_device_interface device_impl = {.set_selection =
                                                                set_selection};
static void make_source(Client *c, Res *r, uint32_t id) {
  child(c, id, &wl_data_source_interface, &source_impl);
}
static void make_device(Client *c, Res *r, uint32_t id, Res *seat) {
  device = child(c, id, &wl_data_device_interface, &device_impl);
}
static const struct wl_data_device_manager_interface data_impl = {
    .create_data_source = make_source, .get_data_device = make_device};
static void global(Client *c, void *data, uint32_t v, uint32_t id) {
  const struct wl_interface *i = data;
  const void *impl =
      i == &wl_compositor_interface            ? (const void *)&compositor_impl
      : i == &xdg_wm_base_interface            ? (const void *)&shell_impl
      : i == &wl_data_device_manager_interface ? (const void *)&data_impl
                                               : (const void *)&manager_impl;
  Res *resource = child(c, id, i, impl);
  if (i == &xdg_wm_base_interface)
    shell = resource;
}
static void external_offer(void) {
  if (source) {
    wl_data_source_send_cancelled(source);
    source = NULL;
  }
  Res *o = child(wl_resource_get_client(device), 0, &wl_data_offer_interface,
                 &offer_impl);
  wl_data_device_send_data_offer(device, o);
  wl_data_offer_send_offer(o, "text/plain;charset=utf-8");
  wl_data_device_send_selection(device, o);
}
static struct wl_event_source *reader;
static int copied(int fd, uint32_t flags, void *p) {
  char buf[256];
  ssize_t n = read(fd, buf, sizeof(buf) - 1);
  assert(n > 0);
  buf[n] = '\0';
  printf("OFFER %s\n", buf);
  wl_event_source_remove(reader);
  close(fd);
  return 0;
}
static int command(int fd, uint32_t flags, void *p) {
  char line[512];
  if (!fgets(line, sizeof(line), stdin)) {
    wl_display_terminate(display);
    return 0;
  }
  line[strcspn(line, "\n")] = 0;
  unsigned key, mods, b, a;
  int begin, end, y = 24;
  char text[256];
  if (!strcmp(line, "quit")) {
    wl_display_terminate(display);
    return 0;
  }
  if (sscanf(line, "key %u %u", &key, &mods) == 2) {
    wl_keyboard_send_modifiers(keyboard, wl_display_next_serial(display), mods,
                               0, 0, 0);
    wl_keyboard_send_key(keyboard, wl_display_next_serial(display), 0, key, 1);
    wl_keyboard_send_key(keyboard, wl_display_next_serial(display), 0, key, 0);
  } else if (sscanf(line, "resize %d %d", &begin, &end) == 2) {
    resizing = 1;
    configure(begin, end);
  } else if (sscanf(line, "mouse_enter %d", &begin) == 1) {
    pointer_enter = wl_display_next_serial(display);
    selected_cursor = NULL;
    wl_pointer_send_enter(pointer, pointer_enter, surface,
                          wl_fixed_from_int(begin), wl_fixed_from_int(24));
  } else if (!strcmp(line, "cursor")) {
    xdg_wm_base_send_ping(shell, wl_display_next_serial(display));
  } else if (sscanf(line, "mouse_move %d %d", &begin, &y) >= 1)
    wl_pointer_send_motion(pointer, 10, wl_fixed_from_int(begin),
                           wl_fixed_from_int(y));
  else if (sscanf(line, "raw_button %u %u", &a, &b) == 2)
    wl_pointer_send_button(pointer, wl_display_next_serial(display), 0, a, b);
  else if (sscanf(line, "button %u", &b) == 1)
    wl_pointer_send_button(pointer, wl_display_next_serial(display), 0, 0x110,
                           b);
  else if (sscanf(line, "touch_down %d", &begin) == 1) {
    wl_touch_send_down(touch, wl_display_next_serial(display), 10, surface, 7,
                       wl_fixed_from_int(begin), wl_fixed_from_int(24));
    wl_touch_send_frame(touch);
  } else if (sscanf(line, "touch_move %d", &begin) == 1) {
    wl_touch_send_motion(touch, 20, 7, wl_fixed_from_int(begin),
                         wl_fixed_from_int(24));
    wl_touch_send_frame(touch);
  } else if (!strcmp(line, "touch_up")) {
    wl_touch_send_up(touch, wl_display_next_serial(display), 30, 7);
    wl_touch_send_frame(touch);
  } else if (!strcmp(line, "touch_cancel"))
    wl_touch_send_cancel(touch);
  else if (sscanf(line, "pre %d %d %255s", &begin, &end, text) == 3)
    zwp_text_input_v3_send_preedit_string(ime, text, begin, end);
  else if (!strncmp(line, "commit ", 7))
    zwp_text_input_v3_send_commit_string(ime, line + 7);
  else if (sscanf(line, "del %u %u", &b, &a) == 2)
    zwp_text_input_v3_send_delete_surrounding_text(ime, b, a);
  else if (!strcmp(line, "save_before_text"))
    save_before_text = 1;
  else if (!strcmp(line, "save"))
    saved = serial;
  else if (!strcmp(line, "old"))
    zwp_text_input_v3_send_done(ime, saved);
  else if (!strcmp(line, "done"))
    zwp_text_input_v3_send_done(ime, serial);
  else if (!strcmp(line, "leave"))
    zwp_text_input_v3_send_leave(ime, surface);
  else if (!strcmp(line, "enter"))
    zwp_text_input_v3_send_enter(ime, surface);
  else if (!strcmp(line, "offer"))
    external_offer();
  else if (!strncmp(line, "send ", 5)) {
    if (write(pasting, line + 5, strlen(line + 5)) < 0)
      puts("CLOSED");
    close(pasting);
    pasting = -1;
  } else if (!strcmp(line, "read")) {
    int fds[2];
    assert(!pipe(fds));
    wl_data_source_send_send(source, "text/plain;charset=utf-8", fds[1]);
    close(fds[1]);
    reader = wl_event_loop_add_fd(wl_display_get_event_loop(display), fds[0],
                                  WL_EVENT_READABLE, copied, NULL);
  } else
    abort();
  return 0;
}
int main(int argc, char **argv) {
  assert(argc == 3);
  slider_mode = !strcmp(argv[2], "slider") || !strcmp(argv[2], "pointer_strip");
  strip_mode = !strcmp(argv[2], "strip") || !strcmp(argv[2], "pointer_strip");
  signal(SIGPIPE, SIG_IGN);
  setbuf(stdout, NULL);
  setbuf(stdin, NULL);
  display = wl_display_create();
  assert(display && wl_display_add_socket(display, argv[1]) == 0);
  assert(wl_display_init_shm(display) == 0);
  const struct wl_interface *globals[] = {
      &wl_compositor_interface, &xdg_wm_base_interface,
      &wl_data_device_manager_interface, &zwp_text_input_manager_v3_interface};
  for (size_t n = 0; n < 3 + (!strcmp(argv[2], "ime")); n++)
    assert(wl_global_create(display, globals[n], n == 0 ? 3 : 1,
                            (void *)globals[n], global));
  assert(wl_global_create(display, &wl_seat_interface, 1, NULL, bind_seat));
  wl_event_loop_add_fd(wl_display_get_event_loop(display), 0, WL_EVENT_READABLE,
                       command, NULL);
  puts("READY");
  wl_display_run(display);
  wl_display_destroy_clients(display);
  wl_display_destroy(display);
}
