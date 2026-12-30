defmodule Visa do
  @moduledoc "Builds a versioned project index using the supplied language adapters."

  def scan(directory, parsers \\ [Visa.Parser.Elixir]) do
    root = Path.expand(directory)
    adapters = for p <- parsers, ext <- p.extensions(), into: %{}, do: {ext, p}

    modules =
      files(root, adapters)
      |> Enum.sort()
      |> Enum.flat_map(fn path ->
        parser = Map.fetch!(adapters, Path.extname(path))
        file = Path.relative_to(path, root)
        parser.parse(File.read!(path), file) |> Enum.map(&Map.put(&1, :file, file))
      end)

    %{version: 1, project: Path.basename(root), modules: modules}
  end

  defp files(dir, adapters) do
    dir
    |> File.ls!()
    |> Enum.flat_map(fn name ->
      path = Path.join(dir, name)

      case File.lstat!(path).type do
        :directory when name not in ["deps", "_build", "node_modules", "cover", "tmp"] ->
          if String.starts_with?(name, "."), do: [], else: files(path, adapters)

        :regular ->
          if Map.has_key?(adapters, Path.extname(name)), do: [path], else: []

        _ ->
          []
      end
    end)
  end
end
