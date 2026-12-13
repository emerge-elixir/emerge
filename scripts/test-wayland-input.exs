# Run from the repository root on Linux. Only this test peer needs the
# Wayland server headers and wayland-scanner; neither is a NIF dependency.
directory =
  Path.join(
    System.tmp_dir!(),
    "emerge-input-" <> Base.url_encode64(:crypto.strong_rand_bytes(8), padding: false)
  )

File.mkdir!(directory)
File.chmod!(directory, 0o700)

run = fn tool, args, opts ->
  case System.cmd(tool, args, opts) do
    {output, 0} -> output
    {output, status} -> raise "#{tool} exited #{status}: #{inspect(output)}"
  end
end

try do
  protocols =
    System.get_env("WAYLAND_PROTOCOLS_DIR") ||
      case System.cmd("pkg-config", ["--variable=pkgdatadir", "wayland-protocols"]) do
        {path, 0} ->
          String.trim(path)

        _ ->
          home = System.get_env("CARGO_HOME", Path.expand("~/.cargo"))

          List.first(Path.wildcard("#{home}/registry/src/*/wayland-protocols-0.32.*/protocols")) ||
            raise "set WAYLAND_PROTOCOLS_DIR to the Wayland protocol XML directory"
      end

  generated =
    for path <- ["stable/xdg-shell/xdg-shell", "unstable/text-input/text-input-unstable-v3"] do
      xml = Path.join(protocols, path <> ".xml")
      dest = Path.join(directory, Path.basename(path))
      run.("wayland-scanner", ["server-header", xml, dest <> ".h"], [])
      run.("wayland-scanner", ["private-code", xml, dest <> ".c"], [])
      dest <> ".c"
    end

  peer = Path.join(directory, "peer")
  flags = run.("pkg-config", ~w(--libs --cflags wayland-server xkbcommon), []) |> String.split()

  run.(
    System.get_env("CC", "cc"),
    ["-std=c11", "-I" <> directory, "native/emerge_skia/tests/wayland_input_peer.c" | generated] ++
      flags ++ ["-o", peer],
    []
  )

  # A single-image Xcursor with a distinctive hotspot. No desktop theme or
  # cursor-shape protocol is needed to identify the default pointer request.
  cursors = Path.join(directory, "probe/cursors")
  File.mkdir_p!(cursors)
  image = 0xFFFD0002
  header = [16, 0x10000, 1, image, 4, 28, 36, image, 4, 1, 4, 4, 2, 1, 0]

  File.write!(Path.join(cursors, "default"), [
    "Xcur",
    Enum.map(header, &<<&1::little-32>>),
    :binary.copy(<<0xFF123456::little-32>>, 16)
  ])

  run.("mix", ~w(test test/emerge_skia/wayland_input_protocol_test.exs),
    into: IO.stream(),
    env: [
      {"WAYLAND_DISPLAY", Path.join(directory, "socket")},
      {"WAYLAND_SOCKET", nil},
      {"XCURSOR_PATH", directory},
      {"XCURSOR_THEME", "probe"},
      {"XCURSOR_SIZE", "4"},
      {"EMERGE_TEST_INPUT_PEER", peer},
      {"EMERGE_SKIA_BUILD", "true"}
    ]
  )
after
  File.rm_rf!(directory)
end
