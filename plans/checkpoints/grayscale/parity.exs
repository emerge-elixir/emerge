# Run with matched test builds in separate checkouts:
# MIX_ENV=test mix run --no-compile /path/to/parity.exs /tmp/main-gray
# Repeat for retained with a different directory and compare with diff -qr.
defmodule GrayParity do
  use Emerge.UI
  @size {73, 52}
  def run(dir) do
    File.mkdir_p!(dir)
    box = [width(px(73)), height(px(52))]
    mid = color_rgb(116, 116, 116)
    panel = fn c -> el([Background.color(c) | box], none()) end
    letter = el([Font.color(mid), Font.size(42), center_x(), center_y()], text("O"))
    overlay = fn bg, fg -> el([Nearby.in_front(fg) | box], bg) end
    ramp = panel.(gradient([:black, :white]))
    # main only accepts file-backed images. Install a temporary, uniform fixture.
    chunk = fn tag, data ->
      <<byte_size(data)::32, tag::binary, data::binary, :erlang.crc32([tag, data])::32>>
    end

    png =
      <<137, "PNG", 13, 10, 26, 10>> <>
        chunk.("IHDR", <<1::32, 1::32, 8, 2, 0, 0, 0>>) <>
        chunk.("IDAT", :zlib.compress(<<0, 116, 116, 116>>)) <> chunk.("IEND", <<>>)

    file = "gray-#{System.pid()}.png"
    path = Application.app_dir(:emerge, "priv/" <> file)
    File.write!(path, png, [:exclusive])

    try do
      scenes(dir, box, mid, panel, letter, overlay, ramp, image([image_fit(:cover) | box], file))
    after
      File.rm!(path)
    end
  end

  defp scenes(dir, box, mid, panel, letter, overlay, ramp, photo) do
    scenes = [
      alpha: panel.(color_rgba(200, 100, 50, 0.5)),
      clear: el(box, none()),
      solid: panel.(mid),
      gradient: ramp,
      faded: el([Transform.alpha(0.75) | box], el(box, panel.(color_rgb(70, 70, 70)))),
      border:
        el(
          [
            Background.color(gradient([:black, :white])),
            Border.width(2),
            Border.color(mid) | box
          ],
          none()
        ),
      text: overlay.(panel.(:white), letter),
      mixed: overlay.(ramp, letter),
      photo: overlay.(photo, letter)
    ]

    for {name, tree} <- scenes,
        fmt <- [:gray8, :gray2, :bw1],
        dither <- if(fmt == :gray8, do: [false], else: [false, true]),
        polarity <- if(fmt == :bw1, do: [:one_is_black, :one_is_white], else: [:one_is_white]) do
      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{
            target: self(),
            size: @size,
            frames: %Emerge.Config.BinaryFrames{
              pixel_format: fmt,
              dither: dither,
              bw1_polarity: polarity
            }
          },
          renderer: [api: :raster],
          assets: [otp_app: :emerge]
        })

      try do
        EmergeSkia.upload_tree(r, tree)
        f = frame(name, fmt, polarity)
        {:ok, rgba} = EmergeSkia.render_to_pixels(r)
        if name == :photo, do: 116 = :binary.first(rgba)
        base = Path.join(dir, Enum.join([name, fmt, dither, polarity], "-"))
        File.write!(base <> ".rgba", rgba)
        File.write!(base <> ".frame", f.storage.data)

        File.write!(
          base <> ".meta",
          inspect({f.format, f.storage.planes, f.visible_rect}, pretty: false)
        )
      after
        EmergeSkia.stop(r)
      end
    end
  end

  defp frame(name, fmt, polarity) do
    receive do
      {:emerge_skia_frame, frame} ->
        :ok = VideoInterop.validate(frame)
        high = :binary.first(frame.storage.data) >= 128

        pending =
          if fmt == :gray8,
            do: :binary.first(frame.storage.data) != 116,
            else: high != (fmt == :bw1 and polarity == :one_is_black)

        if name == :photo and pending,
          do: frame(name, fmt, polarity),
          else: frame
    after
      2500 -> raise "no frame for #{name}/#{fmt}"
    end
  end
end

[dir] = System.argv()
GrayParity.run(dir)
