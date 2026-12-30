defmodule VisaTest do
  use ExUnit.Case, async: true

  defp parse(source), do: Visa.Parser.Elixir.parse(source, "sample.ex")

  test "indexes callable signatures without executing project code" do
    assert [mod] =
             parse(~S"""
             defmodule Sample do
               raise "must not run"
               def read(key, fallback \\ nil)
               def read(key, _) when is_atom(key), do: key
               def read(_, fallback), do: fallback
               defp hidden, do: :ok
               defdelegate size(x), to: Map
               defmacro example do
                 quote do
                   import Generated
                   def generated, do: nil
                   defmodule Fake do end
                 end
               end
             end
             """)

    assert mod.name == "Sample"
    assert mod.line == 1
    assert mod.imports == []

    assert Enum.map(mod.functions, &{&1.name, &1.arity, &1.visibility, &1.line}) == [
             {"read", 1, "public", 3},
             {"read", 2, "public", 3},
             {"hidden", 0, "private", 6},
             {"size", 1, "public", 7}
           ]
  end

  test "resolves explicit imports in lexical scope and separates nested modules" do
    assert [outer, inner, other] =
             parse("""
             alias Helpers.{Math, Text}
             defmodule Outer do
               alias Helpers.IO, as: Output
               import Math, only: [sum: 1]
               import Helpers.Math
               defmodule Inner do
                 import Output
                 import __MODULE__.More
                 def inside(), do: 1
               end
               import Inner
               def outside do
                 alias Text.Special, as: Text
                 import Text
                 :ok
               end
               import Text
             end
             defmodule Other do
               import Output
               import :lists
             end
             """)

    assert outer.imports == [
             "Helpers.Math",
             "Helpers.Text",
             "Helpers.Text.Special",
             "Outer.Inner"
           ]

    assert [%{name: "outside"}] = outer.functions
    assert inner.name == "Outer.Inner"
    assert inner.imports == ["Helpers.IO", "Outer.Inner.More"]
    assert [%{name: "inside"}] = inner.functions
    assert other.imports == [":lists", "Output"]
  end

  test "syntax errors identify the source" do
    assert_raise TokenMissingError, ~r/sample.ex/, fn -> parse("defmodule Broken do") end
  end

  defmodule ExtraParser do
    @behaviour Visa.Parser
    def extensions, do: [".extra"]
    def parse(name, _file), do: [%{name: name, line: 1, functions: [], imports: []}]
  end

  @tag :tmp_dir
  test "scan dispatches by extension, skips generated directories and renders saved JSON", %{
    tmp_dir: dir
  } do
    for folder <- ["lib", "deps", "_build", ".git"] do
      File.mkdir_p!(Path.join(dir, folder))
      File.write!(Path.join([dir, folder, "a.ex"]), "defmodule A do end")
    end

    File.write!(Path.join(dir, "b.exs"), "defmodule B do import A end")
    File.write!(Path.join(dir, "c.extra"), "C")
    File.write!(Path.join(dir, "ignore.txt"), "invalid")
    index = Visa.scan(dir, [Visa.Parser.Elixir, ExtraParser])

    assert Enum.map(index.modules, &{&1.name, &1.file}) == [
             {"B", "b.exs"},
             {"C", "c.extra"},
             {"A", "lib/a.ex"}
           ]

    json = Path.join(dir, "index.json")
    html = Path.join(dir, "index.html")
    Visa.CLI.main(["parse", dir, json])

    assert %{"version" => 1, "modules" => [%{"imports" => ["A"]}, %{"name" => "A"}]} =
             JSON.decode!(File.read!(json))

    File.rm!(Path.join(dir, "b.exs"))
    Visa.CLI.main(["render", json, html])
    assert File.read!(html) =~ File.read!(json)
  end

  test "HTML embeds project data safely and rejects unsupported formats" do
    index = %{version: 1, project: "</script><script>alert(1)</script>", modules: []}
    html = Visa.HTML.render(JSON.encode!(index))
    refute html =~ index.project
    assert html =~ "\\u003c/script>"
    assert_raise ArgumentError, fn -> Visa.HTML.render(JSON.encode!(%{index | version: 2})) end

    assert_raise ArgumentError, fn ->
      Visa.HTML.render(JSON.encode!(%{index | modules: [%{}]}))
    end
  end
end
