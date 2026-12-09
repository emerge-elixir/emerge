# Regenerate the small full/patch packets used by the fixed-clock Rust test.
# MIX_ENV=test mix run --no-compile plans/checkpoints/animation/hover_inputs.exs
Code.require_file("../../../test/support/animated_hit_case_helper.exs", __DIR__)
alias Emerge.Engine
alias EmergeSkia.TestSupport.AnimatedHitCase, as: Scene
dir = Path.expand("../../../native/emerge_skia/tests/fixtures/animated_hover", __DIR__)
File.mkdir_p!(dir)

for {name, scenes} <- [
      {"full", [Scene.tree()]},
      {"placeholder", [Scene.placeholder_tree(), Scene.tree()]},
      {"page", [Scene.page_switch_placeholder_tree(), Scene.page_switch_tree()]},
      {"wrapped", [Scene.demo_like_full_row_placeholder_tree(), Scene.demo_like_full_row_tree()]},
      {"nested",
       [Scene.demo_like_page_switch_placeholder_tree(), Scene.demo_like_tree()] ++
         Enum.map(1..4, &Scene.demo_like_tree_with_log("Mouse #{&1}"))}
    ] do
  [initial | edits] = scenes
  {full, state, _} = Engine.encode_full(Engine.diff_state_new(), initial)
  File.write!(Path.join(dir, "#{name}.0.emrg"), full)

  edits
  |> Enum.with_index(1)
  |> Enum.reduce(state, fn {scene, i}, state ->
    {patch, state, _} = Engine.diff_state_update(state, scene)
    File.write!(Path.join(dir, "#{name}.#{i}.emrg"), patch)
    state
  end)
end
