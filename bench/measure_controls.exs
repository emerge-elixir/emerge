# Generate two non-scrolling controls for profile_retained_measurements.
# MIX_ENV=test mix run bench/measure_controls.exs /tmp

defmodule MeasureControls do
  use Emerge.UI
  alias Emerge.Engine.{Patch, Reconcile}

  def write(dir) do
    unique = for i <- 1..1024, do: el([width(px(i)), height(px(i + 1))], text("Item #{i}"))
    small = column([width(px(120))], [text("A title"), row([], [text("OK"), text("Cancel")])])

    for {name, tree} <- [small: small, unique: column([], unique)] do
      {_, ops, _, _, _} = Reconcile.update(nil, tree, 1, %{}, :assigned)
      File.write!(Path.join(dir, "measure-#{name}.emrg"), Patch.encode(ops))
    end
  end
end

[dir] = System.argv()
MeasureControls.write(dir)
