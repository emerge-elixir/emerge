/* Persistent input client for a PRIVATE wlroots seat. Setup and motion are
 * outside the timed interval. No physical input device or input NIF is used. */
#define _POSIX_C_SOURCE 200809L
#include "virtual-pointer.h"
#include <linux/input-event-codes.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

static struct zwlr_virtual_pointer_manager_v1 *manager;

static void global(void *data, struct wl_registry *registry, uint32_t name,
                   const char *interface, uint32_t version) {
  (void)data;
  (void)version;
  if (!strcmp(interface, zwlr_virtual_pointer_manager_v1_interface.name))
    manager = wl_registry_bind(registry, name,
                               &zwlr_virtual_pointer_manager_v1_interface, 1);
}
static void removed(void *data, struct wl_registry *registry, uint32_t name) {
  (void)data;
  (void)registry;
  (void)name;
}

static uint32_t now_ms(void) {
  struct timespec t;
  clock_gettime(CLOCK_MONOTONIC, &t);
  return (uint32_t)t.tv_sec * 1000u + t.tv_nsec / 1000000;
}

int main(void) {
  setvbuf(stdout, NULL, _IOLBF, 0);
  struct wl_display *d = wl_display_connect(NULL);
  if (!d)
    return 1;
  struct wl_registry *r = wl_display_get_registry(d);
  static const struct wl_registry_listener listener = {global, removed};
  wl_registry_add_listener(r, &listener, NULL);
  if (wl_display_roundtrip(d) < 0 || !manager)
    return 1;
  struct zwlr_virtual_pointer_v1 *p =
      zwlr_virtual_pointer_manager_v1_create_virtual_pointer(manager, NULL);
  if (wl_display_roundtrip(d) < 0)
    return 1;
  puts("ready");

  char line[128];
  unsigned x, y, w, h;
  while (fgets(line, sizeof(line), stdin)) {
    if (sscanf(line, "move %u %u %u %u", &x, &y, &w, &h) == 4 && x < w &&
        y < h) {
      zwlr_virtual_pointer_v1_motion_absolute(p, now_ms(), x, y, w, h);
    } else if (!strcmp(line, "click\n")) {
      zwlr_virtual_pointer_v1_button(p, now_ms(), BTN_LEFT,
                                     WL_POINTER_BUTTON_STATE_PRESSED);
      zwlr_virtual_pointer_v1_frame(p);
      zwlr_virtual_pointer_v1_button(p, now_ms(), BTN_LEFT,
                                     WL_POINTER_BUTTON_STATE_RELEASED);
    } else {
      return 2;
    }
    zwlr_virtual_pointer_v1_frame(p);
    if (wl_display_roundtrip(d) < 0)
      return 1;
    puts("ok");
  }
  wl_display_disconnect(d);
  return 0;
}
