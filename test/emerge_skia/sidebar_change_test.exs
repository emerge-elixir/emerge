defmodule EmergeSkia.SidebarChangeTest do
  use ExUnit.Case, async: false
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp scene(open?, overlay?) do
    change = fn attr -> Animation.change([attr], 400, :ease_in_out) end

    header =
      el(
        [width(fill()), change.(height(px(if open?, do: 25, else: 5))), Background.color(:white)],
        none()
      )

    body = el([width(fill()), height(px(100)), Background.color(:red)], none())

    port =
      column(
        [
          width(fill()),
          height(fill()),
          change.(padding_xy(if(open?, do: 8, else: 4), 2)),
          spacing(5),
          scrollbar_y()
        ],
        [header, body]
      )

    sidebar =
      column(
        [
          if(overlay?, do: key(:sidebar)),
          change.(width(px(if open?, do: 100, else: 40))),
          height(fill()),
          Background.color(:black)
        ],
        [port]
      )

    peer = el([width(fill()), height(fill()), Background.color(:blue)], none())

    if overlay? do
      row([width(fill()), height(fill()), Nearby.in_front(sidebar)], [peer])
    else
      row([width(fill()), height(fill())], [sidebar, peer])
    end
  end

  for policy <- [:reject, :warn_and_skip], overlay <- [false, true] do
    test "#{policy} animates a scrolling sidebar and its header (overlay: #{overlay})" do
      build = fn open? -> scene(open?, unquote(overlay)) end

      {pid, _} =
        Headless.mount({140, 64}, fn -> build.(false) end, [],
          unsupported_features: unquote(policy)
        )

      pixel = fn b, x, y -> binary_part(b, 4 * (y * 140 + x), 4) end
      white = <<255, 255, 255, 255>>
      red = <<255, 0, 0, 255>>
      blue = <<0, 0, 255, 255>>
      closed = Headless.pixels()
      assert pixel.(closed, 40, 4) == blue
      assert pixel.(closed, 4, 4) == white
      assert pixel.(closed, 15, 16) == red
      send(pid, {:scene, fn -> build.(true) end})

      Headless.pixels_matching(fn b ->
        pixel.(b, 52, 4) == white and pixel.(b, 88, 4) == blue and pixel.(b, 4, 4) != white and
          pixel.(b, 7, 4) == white
      end)

      Headless.pixels_matching(fn b ->
        pixel.(b, 99, 4) != blue and pixel.(b, 100, 4) == blue and pixel.(b, 7, 4) != white and
          pixel.(b, 8, 4) == white and pixel.(b, 15, 26) == white
      end)

      send(pid, {:scene, fn -> build.(false) end})
      Headless.pixels_matching(&(&1 == closed))
    end
  end
end
