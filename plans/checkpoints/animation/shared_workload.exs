defmodule SharedWorkload do
  use Emerge.UI

  defp cell(attrs, ink \\ Emerge.UI.Color.color_rgb(30, 100, 200)) do
    # The reference's El leaves have no Empty child.
    %{
      el([height(px(4)), Background.color(ink) | attrs], none())
      | children: []
    }
  end

  def tree(n, looping?, kind, owners, overlays \\ []) do
    owner = fn first, ms, repeat ->
      Animation.animate([[width(px(first))], [width(fill())]], ms, :linear, repeat)
    end

    loop = if looping?, do: [owner.(200, 2000, :loop)], else: []

    row =
      if kind == :upward do
        parent =
          if looping?,
            do: [Animation.animate([[width(px(600))], [width(content())]], 1000, :linear)],
            else: []

        leaf =
          if looping?,
            do: cell([width(px(4)), owner.(40, 2000, :loop)]),
            else: cell([width(px(4))], :red)

        tail = if looping?, do: leaf, else: cell([width(px(4))])
        row([width(fill()), height(px(4)) | parent], [leaf | List.duplicate(tail, owners - 1)])
      else
        foreign =
          cond do
            not looping? -> cell([width(px(4))], :red)
            owners == 32 -> cell([width(px(4)) | loop], :yellow)
            true -> cell([width(px(4)) | loop])
          end

        cells = List.duplicate(cell([width(px(4)), owner.(40, 1000, :once)]), owners)
        row([width(fill()), height(px(4))], cells ++ [foreign])
      end

    passive = cell([width(px(4))])

    column([width(fill()), height(fill()) | overlays], [
      row,
      column(
        [width(fill()), height(content())],
        List.duplicate(passive, n - 3 - owners - if(kind == :coupled, do: 1, else: 0))
      )
    ])
  end
end
