# Run from the compiled disposable emerge_demo. This checks admission, not timing.
alias EmergeDemo.{AppSelector, Showcase, Todo}
for app <- [Todo.App, Showcase.App, AppSelector.App], do: {:ok, _} = app.start_link([])

{pid, msg} =
  AppSelector.App |> Solve.Lookup.solve(:screens) |> Solve.Lookup.event(:set_screen, :showcase)

send(pid, msg)

receive do
  %Solve.Message{
    payload: %Solve.Update{controller_name: :screens, exposed_state: %{current: :showcase}}
  } = change ->
    Solve.Lookup.handle_message(change)
after
  5_000 -> raise "no Showcase update"
end

{:ok, state, config} = EmergeDemo.mount([])
limit = 450 * 1024 * 1024

config = %{
  config
  | renderer: %{
      config.renderer
      | api: :raster,
        unsupported_features: :warn_and_skip,
        workspace_limit_bytes: limit
    },
    output: %Emerge.Config.Headless{target: self(), size: {1280, 720}},
    diagnostics: [logs: []]
}

{:ok, renderer} = EmergeSkia.start(config)

try do
  EmergeSkia.upload_tree(renderer, EmergeDemo.render(state))
  IO.puts("quota limit=#{limit} layout=accepted")
rescue
  e in RuntimeError ->
    if e.message == "renderer_upload failed: live transaction exceeds storage limit" do
      IO.puts("quota limit=#{limit} layout=refused")
    else
      reraise e, __STACKTRACE__
    end
after
  EmergeSkia.stop(renderer)
end
