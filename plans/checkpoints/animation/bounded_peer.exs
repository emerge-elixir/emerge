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
end

[version] = System.argv()
BoundedPeerProbe.run(version)
