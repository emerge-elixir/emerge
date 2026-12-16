defmodule EmergeSkia.DirectVideoFrameTest do
  use ExUnit.Case, async: false
  use Emerge.UI
  alias VideoInterop.{Binary, Format, Frame, Lease, Rect}
  alias VideoInterop.DMABuf
  alias VideoInterop.DMABuf.{Descriptor, FourCC, Layer, Object, Plane}

  test "PRIME publishes the exact tiled modifier with its sync file" do
    modifier = 0x0200_0000_28A0_1F04

    descriptor = %Descriptor{
      objects: [%Object{fd: 0, size: 4096, modifier: modifier}],
      layers: []
    }

    assert %{acquire_sync: :sync_file, modifier: ^modifier} =
             EmergeSkia.HeadlessPrimeSession.prime_stream_contract(
               descriptor,
               %VideoInterop.SyncFile{acquire_fence_fd: 1}
             )
  end

  test "OpenGL PRIME publishes the concrete synchronization and modifier contract" do
    descriptor = %Descriptor{objects: [%Object{fd: 0, size: 4096, modifier: 0}], layers: []}

    assert %{acquire_sync: :sync_file, modifier: 0} =
             EmergeSkia.HeadlessPrimeSession.prime_stream_contract(
               descriptor,
               %VideoInterop.SyncFile{acquire_fence_fd: 1}
             )

    assert %{acquire_sync: :implicit, modifier: 0} =
             EmergeSkia.HeadlessPrimeSession.prime_stream_contract(descriptor, :implicit)
  end

  test "OpenGL PRIME retains per-buffer modifier negotiation for mixed descriptors" do
    descriptor = %Descriptor{
      objects: [%Object{fd: 0, size: 4096, modifier: 0}, %Object{fd: 1, size: 4096, modifier: 1}],
      layers: []
    }

    assert %{modifier: :per_buffer} =
             EmergeSkia.HeadlessPrimeSession.prime_stream_contract(descriptor, :implicit)
  end

  test "binary headless output and video submission use VideoInterop.Frame" do
    {:ok, renderer} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Headless{
          size: {2, 1},
          frames: %Emerge.Config.BinaryFrames{pixel_format: :rgba8888},
          target: self()
        },
        diagnostics: %Emerge.Config.Diagnostics{stats: true},
        renderer: [api: :raster],
        assets: [otp_app: :emerge]
      })

    on_exit(fn -> EmergeSkia.stop(renderer) end)
    viewport = self()
    start_supervised!({Emerge.Runtime.VideoEndpoints, viewport})
    :ok = Emerge.Runtime.VideoEndpoints.register(viewport, renderer)
    on_exit(fn -> Emerge.Runtime.VideoEndpoints.unregister(viewport) end)
    EmergeSkia.upload_tree(renderer, video([width(px(2)), height(px(1))], :preview))
    assert_receive {:emerge_skia_frame, %Frame{storage: %Binary{}} = output}, 1000
    assert :ok = VideoInterop.validate(output)

    {:ok, before} = EmergeSkia.stats(renderer, :peek)

    input =
      Frame.binary(<<255, 0, 0, 255, 0, 255, 0, 255>>,
        width: 2,
        height: 1,
        pixel_format: :rgba8888
      )

    assert :ok = Emerge.submit_video_frame(self(), :preview, input)

    assert_receive {:emerge_skia_frame,
                    %Frame{
                      coded_width: 2,
                      coded_height: 1,
                      storage: %Binary{
                        data: <<255, 0, 0, 255, 0, 255, 0, 255>>,
                        planes: [%Binary.Plane{offset: 0, stride: 8}]
                      },
                      lease: nil
                    }},
                   1000

    {:ok, after_frame} = EmergeSkia.stats(renderer, :peek)

    assert %{
             submitted: 1,
             retained: %{
               published: 1,
               binary_submitted: 1,
               dmabuf_submitted: 0,
               binary_copy: %{count: 1}
             }
           } = after_frame.counters.video

    assert after_frame.timings.layout.count == before.timings.layout.count
    assert after_frame.timings.patch_tree_process.count == before.timings.patch_tree_process.count

    assert after_frame.counters.pipeline.scenes_constructed ==
             before.counters.pipeline.scenes_constructed

    assert :ok = EmergeSkia.submit_video_frame(renderer, :hidden, input)

    assert {:error, {:caller_owned, _}} =
             EmergeSkia.submit_video_frame(renderer, :preview, %{input | coded_height: 0})

    assert {:ok,
            %{
              counters: %{
                video: %{
                  submitted: 3,
                  inactive_dropped: 1,
                  retained: %{rejected: 1, published: 1}
                }
              }
            }} = EmergeSkia.stats(renderer, :take)

    assert {:ok, %{counters: %{video: %{submitted: 0, retained: %{binary_copy: %{count: 0}}}}}} =
             EmergeSkia.stats(renderer, :peek)
  end

  @tag :linux_only
  test "hidden borrowed frame ownership follows the compiled video storage support" do
    {fd, file, path} = open_test_fd()

    on_exit(fn ->
      :ok = :file.close(file)
      File.rm(path)
    end)

    {:ok, renderer} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Headless{
          size: {2, 1},
          frames: %Emerge.Config.BinaryFrames{pixel_format: :rgba8888},
          target: self()
        },
        renderer: [api: :raster],
        assets: [otp_app: :emerge]
      })

    on_exit(fn -> EmergeSkia.stop(renderer) end)
    {state, _} = EmergeSkia.upload_tree(renderer, text("hidden"))
    assert_receive {:emerge_skia_frame, %Frame{}}, 1000
    fourcc = FourCC.from_string!("AB24")
    token = make_ref()
    lease = Lease.new(self(), token)

    frame = %Frame{
      coded_width: 1,
      coded_height: 1,
      visible_rect: %Rect{x: 0, y: 0, width: 1, height: 1},
      format: %Format{
        width: 1,
        height: 1,
        framerate: nil,
        storage: %DMABuf.Format{fourcc: fourcc}
      },
      storage: %Descriptor{
        objects: [%Object{fd: fd, size: 4, modifier: :implicit}],
        layers: [%Layer{fourcc: fourcc, planes: [%Plane{object_index: 0, offset: 0, pitch: 4}]}]
      },
      lease: lease
    }

    if Enum.empty?(EmergeSkia.BuildConfig.compiled_opengl_backends()) and
         Enum.empty?(EmergeSkia.BuildConfig.compiled_vulkan_backends()) do
      assert {:error, {:caller_owned, reason}} =
               EmergeSkia.submit_video_frame(renderer, :preview, frame)

      assert reason =~ "this build accepts VideoInterop.Binary only"
      refute_receive {:video_interop_release, ^token, _}, 30
      assert :ok = Lease.release(lease)
    else
      assert :ok = EmergeSkia.submit_video_frame(renderer, :preview, frame)
    end

    assert_receive {:video_interop_release, ^token, holder}, 1000
    assert holder == lease.holder
    refute_receive {:video_interop_release, ^token, _}, 25

    EmergeSkia.patch_tree(renderer, state, video([width(fill()), height(fill())], :preview))
    assert_receive {:emerge_skia_frame, %Frame{}}, 1000
    active = Lease.new(self(), :active)

    assert {:error, {:caller_owned, _}} =
             EmergeSkia.submit_video_frame(renderer, :preview, %{frame | lease: active})

    refute_receive {:video_interop_release, :active, _}, 25
    :ok = Lease.release(active)
    assert_receive {:video_interop_release, :active, _}
  end

  test "hidden targets consume and drop binary frames" do
    {:ok, renderer} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Headless{
          size: {2, 1},
          frames: %Emerge.Config.BinaryFrames{pixel_format: :rgba8888},
          target: self()
        },
        renderer: [api: :raster],
        assets: [otp_app: :emerge]
      })

    on_exit(fn -> EmergeSkia.stop(renderer) end)
    EmergeSkia.upload_tree(renderer, text("hidden"))
    assert_receive {:emerge_skia_frame, %Frame{}}, 1000
    frame = Frame.binary(<<0, 0, 0, 255>>, width: 1, height: 1, pixel_format: :rgba8888)
    assert :ok = EmergeSkia.submit_video_frame(renderer, :preview, frame)
  end

  alias Emerge.TestSupport.{BoxAssertions, Headless}

  test "an installed feed changes fit, not its box, route or follower" do
    size = {10, 4}

    {viewport, r} =
      Headless.mount(size, fn ->
        row([width(fill()), height(fill())], [
          video(
            [width(px(8)), height(px(4)), Background.color(:blue), Event.on_press(:feed)],
            :preview
          ),
          el(
            [width(px(2)), height(px(4)), Background.color(:green), Event.on_press(:next)],
            none()
          )
        ])
      end)

    base = [{0, 0, 8, 4, 0x0000FFFF}, {8, 0, 2, 4, 0x00FF00FF}]
    assert Headless.pixels() == BoxAssertions.frame(size, base)
    # The first native install may beat the BEAM edit acknowledgement that
    # registers the viewport endpoint. Wait for both before producing.
    Headless.accepted_state(viewport, 1)

    for {w, h, rect} <- [{2, 1, {0, 0, 8, 4, 0xFF0000FF}}, {1, 2, {3, 0, 2, 4, 0xFF0000FF}}] do
      f =
        Frame.binary(:binary.copy(<<255, 0, 0>>, w * h),
          width: w,
          height: h,
          pixel_format: :rgb888
        )

      assert :ok = Emerge.submit_video_frame(viewport, :preview, f)
      expect = BoxAssertions.frame(size, base ++ [rect])
      assert Headless.pixels() == expect
      assert {:ok, ^expect} = EmergeSkia.render_to_pixels(r)
    end

    assert Headless.accepted_state(viewport, 1).accepted |> elem(1) == 1

    for {x, msg} <- [{0.5, :feed}, {8.5, :next}] do
      for phase <- [:press, :release], do: assert(:ok == Headless.button(r, phase, x, 1.0))
      assert_receive {:application, ^msg}
    end
  end

  test "only drawn feeds accept samples across a repeated base and two Nearby overlays" do
    scene = fn active ->
      fn ->
        box = [width(px(1)), height(px(1))]
        preview = video(box, :preview)

        overlays =
          for target <- [:secondary, :other] do
            opacity = if target == active, do: 1.0, else: 0.0
            Nearby.in_front(el([Transform.alpha(opacity) | box], video(box, target)))
          end

        row([], [preview, el(box ++ overlays, preview), preview])
      end
    end

    {pid, r} = Headless.mount({3, 1}, scene.(:secondary))
    red = <<255, 0, 0, 255>>
    green = <<0, 255, 0, 255>>
    blue = <<0, 0, 255, 255>>

    submit = fn target, pixel, receipt ->
      f = Frame.binary(pixel, width: 1, height: 1, pixel_format: :rgba8888)
      assert {:ok, ^receipt} = EmergeSkia.Native.video_frame_submit(r, target, f)
    end

    frame = fn expected ->
      assert Headless.pixels() == expected
      assert {:ok, ^expected} = EmergeSkia.render_to_pixels(r)
    end

    frame.(<<0::96>>)
    submit.("other", green, :released)
    submit.("preview", red, :transferred)
    frame.(red <> red <> red)
    submit.("secondary", green, :transferred)
    frame.(red <> green <> red)
    submit.("preview", blue, :transferred)
    frame.(blue <> green <> blue)

    send(pid, {:scene, scene.(:other)})
    frame.(blue <> blue <> blue)
    submit.("secondary", green, :released)
    submit.("other", red, :transferred)
    frame.(blue <> red <> blue)

    send(pid, {:scene, fn -> none() end})
    frame.(<<0::96>>)
    for name <- ~w(preview secondary other), do: submit.(name, red, :released)
  end

  test "duplicate targets share a sample; retarget and remount start empty" do
    make = fn a, b -> row([], Enum.map([a, b], &video([width(px(1)), height(px(1))], &1))) end

    {pid, r} =
      Headless.mount({2, 1}, fn -> make.(:a, :a) end, [], unsupported_features: :warn_and_skip)

    empty = <<0::32>>
    ink = <<255, 0, 0, 255>>
    f = Frame.binary(ink, width: 1, height: 1, pixel_format: :rgba8888)
    assert Headless.pixels() == empty <> empty
    assert :ok = EmergeSkia.submit_video_frame(r, :a, f)
    assert Headless.pixels() == ink <> ink
    send(pid, {:scene, fn -> make.(:b, :a) end})
    assert Headless.pixels() == empty <> ink
    send(pid, {:scene, fn -> make.(:b, :b) end})
    assert Headless.pixels() == empty <> empty
    assert :ok = EmergeSkia.submit_video_frame(r, :a, f)
    send(pid, {:scene, fn -> make.(:a, :a) end})
    assert Headless.pixels() == empty <> empty
  end

  test "authored video size participates in content layout; a new frame never supplies that size" do
    build = fn size ->
      feed = video([Background.color(:blue)], :feed)
      feed = %{feed | attrs: Map.put(feed.attrs, :image_size, size)}
      row([], [feed, el([width(px(1)), height(px(1)), Background.color(:green)], none())])
    end

    {pid, r} = Headless.mount({6, 2}, fn -> build.({2, 1}) end)

    expected = fn size, ink ->
      BoxAssertions.frame({6, 2}, [{0, 0, size, 1, ink}, {size, 0, 1, 1, 0x00FF00FF}])
    end

    assert Headless.pixels() == expected.(2, 0x0000FFFF)
    f = Frame.binary(<<255, 0, 0, 255, 0, 0>>, width: 2, height: 1, pixel_format: :rgb888)
    assert :ok = EmergeSkia.submit_video_frame(r, :feed, f)
    assert Headless.pixels() == expected.(2, 0xFF0000FF)
    send(pid, {:scene, fn -> build.({4, 1}) end})

    assert Headless.pixels() ==
             BoxAssertions.frame({6, 2}, [
               {0, 0, 4, 1, 0x0000FFFF},
               {1, 0, 2, 1, 0xFF0000FF},
               {4, 0, 1, 1, 0x00FF00FF}
             ])
  end

  test "visible binary crop respects plane offset, padding, MSB order and alpha" do
    {_, r} = Headless.mount({3, 1}, fn -> video([width(px(3)), height(px(1))], :feed) end)
    Headless.pixels()

    for {fmt, opts, row, offset, expect} <- [
          {:gray2, [], <<0b00011011, 0, 255>>, 1,
           <<85, 85, 85, 255, 170, 170, 170, 255, 255, 255, 255, 255>>},
          {:bw1, [bw1_polarity: :one_is_black], <<0b01010000, 0>>, 1,
           <<0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255>>},
          {:gray8, [], <<9, 1, 2, 3, 7, 0>>, 1, <<1, 1, 1, 255, 2, 2, 2, 255, 3, 3, 3, 255>>},
          {:rgba8888, [alpha_mode: :straight], :binary.copy(<<254, 128, 64, 128>>, 5), 1,
           :binary.copy(<<127, 64, 32, 128>>, 3)}
        ] do
      stride = byte_size(row)

      f =
        Frame.binary(
          <<0, row::binary, row::binary>>,
          [width: 5, height: 2, pixel_format: fmt, stride: stride] ++ opts
        )

      f = %{
        f
        | visible_rect: %Rect{x: offset, y: 1, width: 3, height: 1},
          storage: %{f.storage | planes: [%Binary.Plane{offset: 1, stride: stride}]}
      }

      assert :ok = EmergeSkia.submit_video_frame(r, :feed, f)
      assert Headless.pixels() == expect

      assert {:error, {:caller_owned, _}} =
               EmergeSkia.submit_video_frame(r, :feed, %{f | storage: %{f.storage | data: <<>>}})

      assert {:ok, ^expect} = EmergeSkia.render_to_pixels(r)
    end
  end

  test "private exit keeps its presented sample while another occurrence changes" do
    size = {4, 1}
    exit = Animation.animate_exit([[Transform.alpha(1.0)], [Transform.alpha(0.5)]], 600, :linear)

    build = fn show ->
      media = fn attrs -> video([width(px(2)), height(px(1)) | attrs], :preview) end
      ghost = el([key(:old), width(px(2)), height(px(1)), exit], media.([]))

      row(
        [width(fill()), height(fill())],
        if(show, do: [ghost], else: []) ++ [media.([key(:live)])]
      )
    end

    {pid, r} = Headless.mount(size, fn -> build.(true) end)
    Headless.pixels()

    submit = fn pixel ->
      EmergeSkia.submit_video_frame(
        r,
        :preview,
        Frame.binary(pixel, width: 2, height: 1, pixel_format: :rgb888)
      )
    end

    assert :ok = submit.(<<255, 0, 0, 255, 0, 0>>)
    assert Headless.pixels() == :binary.copy(<<255, 0, 0, 255>>, 4)
    send(pid, {:scene, fn -> build.(false) end})
    Headless.pixels_matching(fn <<red, 0, 0, alpha, _::binary>> -> red > 0 and alpha > 0 end)
    assert :ok = submit.(<<0, 255, 0, 0, 255, 0>>)

    Headless.pixels_matching(fn
      <<red, 0, 0, a, _::32, 0, 255, 0, 255, _::32>> -> red > 0 and a > 0
      _ -> false
    end)
  end

  test "cover crops the source and duplicate target names stay renderer-local" do
    view = fn -> video([width(px(2)), height(px(2)), image_fit(:cover)], :a) end
    {_, a} = Headless.mount({2, 2}, view)
    Headless.pixels()
    {_, b} = Headless.mount({2, 2}, view)
    Headless.pixels()
    data = :binary.copy(<<255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255>>, 2)

    assert :ok =
             EmergeSkia.submit_video_frame(
               a,
               :a,
               Frame.binary(data, width: 4, height: 2, pixel_format: :rgb888)
             )

    assert Headless.pixels() == :binary.copy(<<0, 255, 0, 255, 0, 0, 255, 255>>, 2)
    assert {:ok, <<0::128>>} = EmergeSkia.render_to_pixels(b)
  end

  test "a fast producer coalesces under the configured output rate" do
    {_, r} =
      Headless.mount({1, 1}, fn -> video([width(fill()), height(fill())], :feed) end, [],
        target_fps: 2
      )

    Headless.pixels()

    for value <- 1..100 do
      f = Frame.binary(<<value>>, width: 1, height: 1, pixel_format: :gray8)
      assert :ok = EmergeSkia.submit_video_frame(r, :feed, f)
    end

    # No FIFO of the preceding 99 frames. An interleaving delivery on a very
    # slow builder does not invalidate latest-wins.
    assert Headless.pixels_matching(&(&1 == <<100, 100, 100, 255>>), 2000)
    refute_receive {:emerge_skia_frame, _}, 50
  end

  if System.get_env("EMERGE_TEST_STAGES") == "headless" do
    test "ready is not installed membership; an offline submission cannot seed a remount" do
      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {2, 1}},
          renderer: [api: :raster],
          assets: [otp_app: :emerge]
        })

      on_exit(fn -> EmergeSkia.stop(r) end)

      gate = fn held ->
        assert :ok == EmergeSkia.Native.renderer_stage_nif(r, :opportunity, held)
      end

      ready = fn rev -> assert_receive {:emerge_stage, :ready, _, ^rev}, 1500 end
      feed = video([width(px(2)), height(px(1))], :feed)
      f = Frame.binary(<<255, 0, 0, 0, 255, 0>>, width: 2, height: 1, pixel_format: :rgb888)
      gate.(true)
      {s, _} = EmergeSkia.upload_tree(r, feed)
      ready.(1)
      assert {:ok, :released} = EmergeSkia.Native.video_frame_submit(r, "feed", f)
      gate.(false)
      assert Headless.pixels() == <<0::64>>
      assert {:ok, :transferred} = EmergeSkia.Native.video_frame_submit(r, "feed", f)
      redgreen = <<255, 0, 0, 255, 0, 255, 0, 255>>
      assert Headless.pixels() == redgreen
      gate.(true)
      {next, _} = EmergeSkia.patch_tree(r, s, none())
      ready.(2)
      assert {:ok, :transferred} = EmergeSkia.Native.video_frame_submit(r, "feed", f)
      assert {:ok, ^redgreen} = EmergeSkia.render_to_pixels(r)
      gate.(false)
      assert Headless.pixels() == <<0::64>>
      assert {:ok, :released} = EmergeSkia.Native.video_frame_submit(r, "feed", f)
      EmergeSkia.patch_tree(r, next, feed)
      assert Headless.pixels() == <<0::64>>
    end
  end

  defp open_test_fd do
    path =
      Path.join(System.tmp_dir!(), "emerge-video-frame-#{System.unique_integer([:positive])}")

    {:ok, file} = :file.open(String.to_charlist(path), [:read, :write])

    fd =
      "/proc/self/fd/*"
      |> Path.wildcard()
      |> Enum.find_value(fn fd_path ->
        case File.read_link(fd_path) do
          {:ok, ^path} -> fd_path |> Path.basename() |> String.to_integer()
          _other -> nil
        end
      end)

    {fd || flunk("could not find test file descriptor"), file, path}
  end
end
