# An independent scroll control with plain text, solid row fills and a varying
# numeric column. Unlike Cards it uses neither paragraphs nor syntax spans.
defmodule ScrollLedger do
  use Emerge.UI

  def generate(path) do
    rows =
      for i <- 1..240 do
        id = Integer.to_string(i) |> String.pad_leading(4, "0")
        amount = rem(9137 * i, 100_000)
        bg = if rem(i, 2) == 0, do: color(:slate, 100), else: :white

        row([width(fill()), height(px(20)), Background.color(bg)], [
          el([width(px(80))], text("##{id}")),
          el([width(px(355))], text("Invoice #{id}    North district / Account #{i}")),
          el([width(px(100)), Font.color(color(:slate, 600))], text("$#{amount}.00"))
        ])
      end

    tree =
      column(
        [width(px(560)), height(px(398)), scrollbar_y(), Background.color(:white), Font.size(14)],
        rows
      )

    {wire, _, _} = Emerge.Engine.encode_full(Emerge.Engine.diff_state_new(), tree)
    File.write!(path, wire)
  end
end

ScrollLedger.generate(System.fetch_env!("LEDGER_WIRE"))
