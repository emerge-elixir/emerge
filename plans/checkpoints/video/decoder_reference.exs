# Independent test-only VA download of frame 177. Never used by a renderer or
# producer. Compare the output capture against limited, left-sited BT.709.
defmodule DecoderReference do
  def load(path, node) do
    if System.get_env("EMERGE_VIDEO_REFERENCE") == "1" do
      {reference, 0} =
        System.cmd("ffmpeg", [
          "-loglevel",
          "error",
          "-hwaccel",
          "vaapi",
          "-hwaccel_device",
          node,
          "-hwaccel_output_format",
          "vaapi",
          "-i",
          path,
          "-vf",
          "select=eq(n\\,176),hwdownload,format=nv12",
          "-frames:v",
          "1",
          "-pix_fmt",
          "yuv420p",
          "-f",
          "rawvideo",
          "-"
        ])

      194_400 = byte_size(reference)
      for y <- 2..267, x <- 2..477, v <- rgb(reference, x, y), into: <<>>, do: <<v>>
    end
  end

  def check(renderer, expected) do
    # The NIF receipt is not an install receipt. At end-of-stream there is no replacement
    # to overtake the capture. Exclude the chroma padding boundary.
    max_error =
      Enum.reduce_while(1..30, 255, fn _, _ ->
        Process.sleep(10)
        {:ok, actual} = EmergeSkia.render_to_pixels(renderer, region: {2, 2, 476, 266})
        err = compare(actual, expected, 0)
        if err <= 3, do: {:halt, err}, else: {:cont, err}
      end)

    IO.puts("Frame 177: maximum RGB channel error #{max_error}/255 against VA reference")
    true = max_error <= 3
  end

  defp compare(<<>>, <<>>, err), do: err

  defp compare(<<r, g, b, 255, tail::binary>>, <<a, c, d, ref::binary>>, err) do
    compare(tail, ref, max(err, max(abs(r - a), max(abs(g - c), abs(b - d)))))
  end

  defp rgb(yuv, x, y) do
    l = (:binary.at(yuv, y * 480 + x) - 16) / 219
    dx = rem(x, 2) / 2
    dy = if rem(y, 2) == 0, do: 0.75, else: 0.25
    i = div(x, 2) + 240 * div(y - 1, 2)

    [u, v] =
      for base <- [480 * 270, 480 * 270 + 240 * 135] do
        blend = fn off -> :binary.at(yuv, off) * (1 - dx) + :binary.at(yuv, off + 1) * dx end
        (blend.(base + i) * (1 - dy) + blend.(base + i + 240) * dy - 128) / 224
      end

    Enum.map([l + 1.5748 * v, l - 0.187324 * u - 0.468124 * v, l + 1.8556 * u], fn c ->
      z = if c < 0.081, do: c / 4.5, else: :math.pow((c + 0.099) / 1.099, 1 / 0.45)
      rgb = if z < 0.0031308, do: z * 12.92, else: 1.055 * :math.pow(z, 1 / 2.4) - 0.055
      min(255, max(0, round(rgb * 255)))
    end)
  end
end
