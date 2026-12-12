defmodule EmergeSkia.TodoPlaceholderTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp placeholder("") do
    hint =
      el(
        [
          key(:placeholder),
          padding(16),
          center_y(),
          Font.size(24),
          Font.italic(),
          Font.color(color_rgba(0, 0, 0, 180 / 255)),
          Event.on_click(:behind)
        ],
        text("What needs to be done?")
      )

    [Nearby.behind_content(hint)]
  end

  defp placeholder(_value), do: []

  defp scene(slot, value, scroll) do
    editor =
      Input.text(
        [
          key(:editor),
          width(fill()),
          height(fill()),
          padding(15),
          Font.size(24),
          Font.color(:black),
          Background.color(color_rgba(255, 255, 255, 0)),
          Border.width(1),
          Border.color(:white),
          Interactive.focused([Border.color(:blue)]),
          Event.on_focus(:focused),
          Event.on_change(:edit)
        ],
        value
      )

    attrs = [width(fill()), height(px(64)), Background.color(:white) | placeholder(value)]

    host =
      case slot do
        :ordinary -> el(attrs, editor)
        :front -> el([Nearby.in_front(editor) | attrs], none())
      end

    column(
      [
        width(fill()),
        height(fill()),
        scrollbar_y(),
        scroll_y(scroll),
        Scroll.config(thumb: :never)
      ],
      [host, el([width(fill()), height(px(64)), Background.color(:blue)], none())]
    )
  end

  # Exclude the caret and the first character, so neither counts as the hint.
  defp hint_pixels(pixels) do
    for y <- 18..49, into: <<>>, do: binary_part(pixels, (y * 260 + 48) * 4, (230 - 48) * 4)
  end

  defp dark_ink(pixels, columns) do
    for y <- 18..49,
        x <- columns,
        <<r, g, b, 255>> = binary_part(pixels, (y * 260 + x) * 4, 4),
        r < 235 and g < 235 and b < 235,
        do: {x, y}
  end

  defp focused?(<<0, 0, 255, 255, _::binary>>), do: true
  defp focused?(_), do: false

  for slot <- [:ordinary, :front] do
    test "Todo hint survives edits and scroll behind the #{slot} editor" do
      build = fn value, scroll -> fn -> scene(unquote(slot), value, scroll) end end
      empty = build.("", 0.0)

      cold =
        EmergeSkia.TreeRenderer.render_to_pixels(
          empty.(),
          [otp_app: :emerge, width: 260, height: 64],
          5000
        )

      {pid, r} = Headless.mount({260, 64}, empty)
      assert Headless.pixels() == cold
      hint = hint_pixels(cold)
      dark = dark_ink(cold, 48..229)
      assert length(dark) > 40

      [{x, y} | _] = dark
      :ok = Headless.button(r, :press, x, y)
      :ok = Headless.button(r, :release, x, y)
      assert_receive {:application, :focused}
      assert hint_pixels(Headless.pixels_matching(&focused?/1)) == hint
      :ok = EmergeSkia.send_input(r, {:text_commit, {"X", []}})
      assert_receive {:application, {:edit, "X"}}
      send(pid, {:scene, build.("X", 0.0)})
      white = :binary.copy(<<255>>, byte_size(hint))
      typed = Headless.pixels_matching(&(focused?(&1) and hint_pixels(&1) == white))
      assert length(dark_ink(typed, 17..30)) > 40

      :ok = EmergeSkia.send_input(r, {:key, {:backspace, :press, []}})
      assert_receive {:application, {:edit, ""}}
      send(pid, {:scene, empty})
      Headless.pixels_matching(&(focused?(&1) and hint_pixels(&1) == hint))
      send(pid, {:scene, build.("", 1.0)})
      blue = :binary.copy(<<0, 0, 255, 255>>, 260 * 64)
      Headless.pixels_matching(&(&1 == blue))
      send(pid, {:scene, empty})
      Headless.pixels_matching(&(focused?(&1) and hint_pixels(&1) == hint))
      :ok = EmergeSkia.send_input(r, {:text_commit, {"Y", []}})
      assert_receive {:application, {:edit, "Y"}}
      refute_received {:application, {:behind, _}}
    end
  end
end
