# Run this same file from each checkout with its own BEAM/NIF. Pass `main`
# on 1807828 and `retained` on this branch. No window or synthetic footprints.
defmodule BoundedPeerProbe do
  use Emerge.UI
  alias EmergeSkia.TreeRenderer

  def run(version) when version in ["main", "retained"] do
    for {wrap, dim, cross, w, h, stride} <- [
          {&row/2, &width/1, &height/1, 80, 10, 4},
          {&column/2, &height/1, &width/1, 10, 80, 40}
        ],
        cap <- [14, 40] do
      leaf = fn l, ink, attrs ->
        el([dim.(l), cross.(fill()), Background.color(ink) | attrs], none())
      end

      tail = [leaf.(min(px(cap), fill()), :green, []), leaf.(fill(), :blue, [])]

      scene = fn size, anim ->
        wrap.([dim.(px(80)), cross.(fill())], [leaf.(size, :red, anim) | tail])
      end

      run = Animation.animate([[dim.(px(8))], [dim.(fill())]], 600, :linear)
      opts = [otp_app: :emerge, width: w, height: h]
      ordinary = scene.(px(8), [])
      active = scene.(fill(), [run])
      pixels = TreeRenderer.render_to_pixels(ordinary, opts, 5000)
      ^pixels = TreeRenderer.render_to_pixels(active, opts, 5000)
      png = TreeRenderer.render_to_png(ordinary, opts, 5000)
      ^png = TreeRenderer.render_to_png(active, opts, 5000)
      green = Kernel.min(36, cap)
      blue = if version == "main", do: 36, else: 72 - green

      for i <- 0..79 do
        ink =
          cond do
            i < 8 -> <<255, 0, 0, 255>>
            i < 8 + green -> <<0, 255, 0, 255>>
            i < 8 + green + blue -> <<0, 0, 255, 255>>
            true -> <<0, 0, 0, 0>>
          end

        ^ink = binary_part(pixels, i * stride, 4)
      end

      IO.inspect({version, {w, h}, cap, [8, green, blue, 72 - green - blue]},
        label: "red/green/blue/clear"
      )
    end
  end

  # The clipped endpoint test compares each implementation with *its own*
  # ordinary layout. A bound on a static child is not an animated key.
  def port(version) when version in ["main", "retained"] do
    for {wrap, dim, cross, port, w, h} <- [
          {&row/2, &width/1, &height/1, scrollbar_x(), 620, 40},
          {&column/2, &height/1, &width/1, scrollbar_y(), 40, 620}
        ],
        floor <- [true, false] do
      leaf = fn len, ink ->
        el([dim.(len), cross.(px(40)), Background.color(ink), Event.on_click(ink)], none())
      end

      scene = fn a, b ->
        wrap.([dim.(px(600)), cross.(px(40)), port], [leaf.(a, :red), leaf.(b, :blue)])
      end

      bound = if floor, do: max(px(700), fill(1)), else: min(px(50), fill(1))

      {red, blue} =
        cond do
          floor -> {700, if(version == "main", do: 300, else: 0)}
          version == "main" -> {50, 300}
          true -> {50, 550}
        end

      actual = scene.(bound, fill())
      plain = scene.(px(red), px(blue))
      opts = [otp_app: :emerge, width: w, height: h]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3] do
        bytes = render.(actual, opts, 5000)
        ^bytes = render.(plain, opts, 5000)
      end

      IO.inspect({version, {w, h}, red, blue}, label: "clipped endpoint: ordinary child extents")
    end
  end
end

case System.argv() do
  [version] -> BoundedPeerProbe.run(version)
  [version, "port"] -> BoundedPeerProbe.port(version)
end
