# Set up a viewport

A viewport is an Elixir process that displays an Emerge UI and receives its
events. On macOS and Wayland, a viewport opens a window.

In this tutorial you will create a small counter viewport, start it, and add it
to a supervision tree.

## Viewport configuration

This example uses a desktop window: normal Linux defaults to Wayland/OpenGL and
macOS uses its Metal window host. For DRM, headless output, Nerves/Raspberry Pi,
rendering API choices or build settings, see the
[viewport documentation](https://hexdocs.pm/emerge/Emerge.html#module-viewport-configuration).
It explains compile-time support versus runtime selection, target defaults,
configuration examples, and inspecting/rebuilding native support.

During development on retained Wayland, DRM or binary headless, a viewport can opt
into a partial UI instead of rejecting a known missing feature:

```elixir
%Emerge.Config{output: output, renderer: [unsupported_features: :warn_and_skip]}
```

On retained Wayland and binary headless, both policies run `Animation.animate/4`
on an `el` with no interaction-style overrides of its own. Each keyframe may
combine `Transform.move_x/1`, `move_y/1`, `rotate/1`, `scale/1` and `alpha/1`
from `Emerge.UI.Transform`. These change paint without moving sibling slots.
Use `Emerge.UI.rotate/1` instead of `Transform.rotate/1` to also change the
space occupied in layout; this requires pixel width and height, set on the
owner or in the keyframes. On an `el` that isn't itself a scrollport, keyframes
can also set `width(px(...))` and `height(px(...))`. These resize the box and
reflow its siblings; they don't stretch the painted image. All keyframes must
set the same fields. `fill()` and `content()` aren't supported as keyframe
endpoints yet.

Two paint-only tracks can also run on an owner without interaction-style overrides:
`Svg.color(gradient(...))` on `svg`, and a list of box shadows on `el`. Each
keyframe must set only that property, with the same number of stops (2–256)
or shadows throughout. Use all `color_rgb` or all `color_rgba` values across
the track; named colors, gradient shadow inks and solid-to-gradient transitions
are not yet supported in keyframes. This does not limit static gradients.

Both policies also support `Animation.change([width(px(w))], duration, curve)`
on a non-scrollport `el` without its own interaction overrides, layout rotation
or regular animation. Declare it from mount: the first frame uses `w` immediately,
and subsequent changes reflow siblings from the last displayed width. Changing
the duration or curve alone does not restart the transition. To add the policy
to an existing plain pixel width, first attach it at that same value; changing
the width in the same patch as attaching it is not supported.

For an expanding label, declare `Animation.change([width(content())], 500, :linear)`
from mount on an unpadded `el` containing one unpadded, single-line Text, at
the root or as an ordinary child of a `row`. Edit the text normally: its ink
changes immediately, while the wrapper and its siblings move from the last
displayed width to the new text measurement. Solid background colors in the
wrapper's interaction styles are supported. Use natural or literal pixel width
on the Text, without layout rotation, scale or its own interaction overrides,
and nonnegative letter/word spacing on the label path. This does not support switching
between pixels and content, fill weights, or animating general container sizes.

For an accordion, keep `Animation.change([height(content())], 450, :ease_in_out)`
on an unpadded, fill-width `el` from mount. Swap its child between `none()` and
a fill-width paragraph containing one plain text node. The paragraph wraps at
its actual width; its contents change immediately, but the panel and following
siblings reflow from the last displayed height. Put the panel in a natural-height
column at the root or directly inside a pixel-height `el`. Give the column and
that outer box fill or pixel widths. Use nonnegative text spacing; leave layout
rotation, interaction overrides and scrollbars off the animated panel and its
body. This is not a general transition between pixel, content and fill heights.

To slide or fade in a newly mounted `el`, use `Animation.animate_enter/4` with
keyframes of `Transform.move_x/1`, `move_y/1` or `alpha/1` (alone or
together). Keep each translation within ±65,536 logical pixels. The first
installed frame shows the start pose. Edits to the same mounted element do not
replay it. Use `:loop` to repeat indefinitely or a positive count for a finite run. Finite completion restores the latest ordinary attributes, not the last
keyframe. One-shot rendering uses the ordinary attributes. Keep regular/change
animation and interaction styles off this owner for its mounted lifetime.

To keep a departing notification visible, give that `el` an
`Animation.animate_exit/4` with the same once-only translation/alpha fields.
Use a non-root `el` in an `el`, row or column, with no child or a single
ordinary text/empty child. The card can itself be a Nearby panel, but cannot
host Nearby panels. Leave scrollbars, scroll positions, layout scale, file
backgrounds, interaction styles and size/regular animation off the card and
child. An entrance on the card can be interrupted by its exit.

On removal, the card starts from its displayed pose and keeps its layout
space until its last frame is displayed. It no longer receives input. Showing
another card with the same key during dismissal mounts a new card; it does not
reverse the departing one. One-shot export never plays the dismissal.

Other animation declarations are still unsupported: in
`:warn_and_skip` they are left off their owner; other attributes and callbacks
still work. Both policies keep font families and letter/word spacing,
including inside interaction styles. An unsupported element such as video is
omitted together with its children and Nearby panels. Each skipped feature logs
once per renderer. Both policies use registered fonts on the first frame. An unregistered
family falls back to the default face; an unreadable or invalid font file fails startup. Leave the option out (or use `:reject`) in CI
and production for strict behavior. The policy does not repair malformed input,
retry rejected transactions, or change raw EMRG decoding.

For a large tree on either retained output, set the per-workspace credit limit
when starting the viewport, for example `renderer: [workspace_limit_bytes: 1_073_741_824]`
for 1 GiB instead of the default 512 MiB. Overlapping workspaces share a
separate total of twice that limit. Neither limit is an RSS target. Tree
headroom and all other admission checks still apply.

## Define the viewport

Create a module that uses `Emerge`:

```elixir
defmodule MyApp.View.Counter do
  use Emerge

  @impl Viewport
  def mount(opts) do
    output = %Emerge.Config.Window{
      title: Keyword.get(opts, :title, "Counter"),
      size: Keyword.get(opts, :size, {800, 600})
    }

    {:ok, %{count: 0}, %Emerge.Config{output: output}}
  end

  @impl Viewport
  def render(%{count: count}) do
    row(
      [
        Background.color(color(:slate, 800)),
        Font.color(color(:white)),
        spacing(12),
        padding(12)
      ],
      [
        button([Event.on_press(:decrement)], text("-")),
        el([padding(10)], text("Count: #{count}")),
        button([Event.on_press(:increment)], text("+"))
      ]
    )
  end

  defp button(attrs, content) do
    Input.button(
      attrs ++
        [
          padding(10),
          Background.color(color(:sky, 500)),
          Border.rounded(8)
        ],
      content
    )
  end

  @impl Viewport
  def handle_info(:increment, state) do
    {:noreply, Viewport.rerender(%{state | count: state.count + 1})}
  end

  def handle_info(:decrement, state) do
    {:noreply, Viewport.rerender(%{state | count: state.count - 1})}
  end
end
```

`use Emerge` makes the UI helpers available and aliases `Emerge` as
`Viewport` inside the module.

## Mount state and configuration

`mount/1` receives your application-defined startup arguments as a keyword list.
It returns state and a typed configuration:

```elixir
output = %Emerge.Config.Window{title: "Counter", size: {800, 600}}
{:ok, %{count: 0}, %Emerge.Config{output: output}}
```

State must be a map and is passed to `render/1` and event callbacks. The
`:__emerge__` key is reserved for Emerge.

The third tuple item must be `%Emerge.Config{}`, not the startup arguments or a
renderer keyword list. The example deliberately translates its `:title` and
`:size` arguments into a window record. Callers cannot override arbitrary renderer
fields unless your `mount/1` chooses to expose them.

A viewport without local state can return `{:ok, %Emerge.Config{}}` and implement
`render/0`. All config groups have defaults. To customize drawing, for example,
add `renderer: %Emerge.Config.Renderer{api: :raster}` to the root config.

## Render UI

`render/1` returns an Emerge UI tree. It runs once when the viewport starts and
again after you request a rerender.

This tutorial uses `row/2`, `text/1`, and `Input.button/2`. The next tutorial,
[Describe your UI](describe_ui.md), explains elements, layout, and styling in
detail.

## Handle events

The buttons declare messages with `Event.on_press/1`:

```elixir
Input.button([Event.on_press(:increment)], text("+"))
```

Passing only a message sends it back to the viewport process. Handle it with
`handle_info/2`:

```elixir
@impl Viewport
def handle_info(:increment, state) do
  {:noreply, Viewport.rerender(%{state | count: state.count + 1})}
end
```

Update the state, pass it to `Viewport.rerender/1`, and return the resulting
state. `rerender/1` schedules the UI update; it does not call `render/1` immediately.

To send an event to another process, pass `{pid, message}`:

```elixir
Event.on_press({worker_pid, :save})
```

## Start the viewport

From `iex -S mix`:

```elixir
{:ok, viewport} = MyApp.View.Counter.start_link()
```

On Linux desktop this opens a Wayland window. On macOS it opens a macOS window.

Override mounted defaults when needed:

```elixir
{:ok, viewport} =
  MyApp.View.Counter.start_link(
    title: "Counter Example",
    size: {1024, 768}
  )
```

Here `title` and `size` are arguments interpreted by this particular module's
`mount/1`, not globally recognized renderer options. GenServer startup options
such as `name: MyApp.Counter` remain separate from the returned configuration.
See [configuration records](https://hexdocs.pm/emerge/Emerge.Config.html) for DRM,
headless output, live fields, assets and diagnostics.

## Supervise the viewport

A viewport can be supervised like any other child:

```elixir
defmodule MyApp.Application do
  use Application

  @impl true
  def start(_type, _args) do
    children = [
      MyApp.View.Counter
    ]

    Supervisor.start_link(children,
      strategy: :one_for_one,
      name: MyApp.Supervisor
    )
  end
end
```

Pass startup options through `child_spec/1`:

```elixir
children = [
  MyApp.View.Counter.child_spec(
    title: "Counter In App",
    size: {1024, 768}
  )
]
```

## Optional: show the count in the window title

Add this callback to the counter module to make the title follow its state:

```elixir
@impl Viewport
def config(previous, state) do
  output = %{previous.output | title: "Count: #{state.count}"}
  %{previous | output: output}
end
```

It runs before the first render and again when you request a rerender. Updating
`previous.output` preserves the window's size and backend. Supplying a new window
record instead would use defaults for fields you omit.

Use `config(previous)` when no local state is needed; implement only one arity.
Window titles can change while running, but settings such as the renderer API,
assets and initial size require a new viewport. See
[configuration records](https://hexdocs.pm/emerge/Emerge.Config.html) for other settings.

Raw input is opt-in and separate from the buttons above. See
[Handle input](handle_input.md) for element-local mouse positions, captured dragging
and window-level observation with `handle_input/2`.

## Next

Continue with [Describe your UI](describe_ui.md) to learn how to build and style
the tree returned by `render/0` or `render/1`.
