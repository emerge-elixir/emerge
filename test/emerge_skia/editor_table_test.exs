defmodule EmergeSkia.EditorTableTest do
  use ExUnit.Case, async: false
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp rows do
    for n <- 1..200 do
      row([key({:row, n}), width(fill()), height(px(24))], [
        el(
          [key({:label, n}), width(px(80)), height(fill()), Background.color(color_rgb(n, 0, 0))],
          text("Row #{n}")
        ),
        Input.text(
          [
            key({:field, n}),
            width(fill()),
            height(fill()),
            Background.color(:white),
            Event.on_change({:edit, n})
          ],
          "42"
        )
      ])
    end
  end

  defp group(name, children) do
    column(
      [
        key(name),
        width(fill()),
        height(content()),
        scrollbar_y(),
        Animation.animate_enter([[height(px(0))], [height(content())]], 180, :ease_out),
        Animation.animate_exit([[height(content())], [height(px(0))]], 350, :ease_in)
      ],
      children
    )
  end

  defp scene(mode) do
    children =
      case mode do
        :open -> [group(:outer, [group(:inner, rows())])]
        :closed -> []
        _ -> rows()
      end

    status = if mode == :closed, do: :blue, else: :red

    row([width(fill()), height(fill())], [
      el(
        [
          key({:status, mode}),
          width(px(8)),
          height(fill()),
          Background.color(status),
          if(mode == :open,
            do:
              Animation.animate_enter([[Transform.alpha(0)], [Transform.alpha(1)]], 400, :linear)
          )
        ],
        none()
      ),
      column(
        [key(:port), width(fill()), height(fill()), if(mode != :flat, do: scrollbar_y())],
        children
      )
    ])
  end

  defp marker(p, y), do: binary_part(p, 4 * (320 * y + 84), 4)
  defp red?(p), do: binary_part(p, 0, 4) == <<255, 0, 0, 255>>

  defp visible(n, y \\ 10),
    do: Headless.pixels_matching(&(red?(&1) and marker(&1, y) == <<n, 0, 0, 255>>))

  defp click(r, y), do: Enum.each([:press, :release], &Headless.button(r, &1, 240, y))
  defp commit(r, s), do: assert(:ok == EmergeSkia.send_input(r, {:text_commit, {s, []}}))

  defp press(r, k, mods \\ []),
    do: assert(:ok == EmergeSkia.send_input(r, {:key, {k, :press, mods}}))

  defp scroll(r, dy),
    do: assert(:ok == EmergeSkia.send_input(r, {:pointer_scroll, {{0, dy}, {160, 10}}}))

  for mode <- [:flat, :scroll] do
    test "200 #{mode} inputs retain independent predictions and Tab order" do
      {_, r} = Headless.mount({320, 240}, fn -> scene(unquote(mode)) end)
      visible(1)
      click(r, 10)
      paste = String.duplicate("猫", 512)
      commit(r, paste)
      press(r, :a, [:ctrl])
      press(r, :c, [:ctrl])
      press(r, :tab)
      press(r, :a, [:ctrl])
      press(r, :v, [:ctrl])
      expected = "42" <> paste
      assert_receive {:application, {:edit, 1, ^expected}}
      assert_receive {:application, {:edit, 2, ^expected}}
      press(r, :tab, [:shift])
      commit(r, "!")
      after_tab = expected <> "!"
      assert_receive {:application, {:edit, 1, ^after_tab}}
      refute_received {:application, _}
    end
  end

  test "nested 200-row groups scroll, lose input on departure and remount fresh" do
    {pid, r} = Headless.mount({320, 240}, fn -> scene(:closed) end)
    closed = Headless.pixels()
    show = fn mode -> send(pid, {:scene, fn -> scene(mode) end}) end
    show.(:open)
    visible(10, 230)
    click(r, 10)
    commit(r, "A")
    assert_receive {:application, {:edit, 1, "42A"}}
    scroll(r, -99 * 24)
    visible(100)
    click(r, 10)
    commit(r, "B")
    assert_receive {:application, {:edit, 100, "42B"}}
    scroll(r, -10_000)
    visible(200, 230)
    click(r, 230)
    commit(r, "C")
    assert_receive {:application, {:edit, 200, "42C"}}
    scroll(r, 10_000)
    visible(1)
    click(r, 10)
    commit(r, "D")
    assert_receive {:application, {:edit, 1, "42AD"}}

    for _ <- 1..3 do
      show.(:closed)
      # The independent status stripe proves removal installed, while ink still departs.
      Headless.pixels_matching(
        &(binary_part(&1, 0, 4) == <<0, 0, 255, 255>> and marker(&1, 10) == <<1, 0, 0, 255>>)
      )

      click(r, 10)
      commit(r, "ignored")
      show.(:open)
      visible(1)
      click(r, 10)
      commit(r, "new")
      assert_receive {:application, {:edit, 1, "42new"}}
      refute_received {:application, _}
    end

    show.(:closed)
    Headless.pixels_matching(&(&1 == closed))
  end
end
