defmodule Visa.HTML do
  @moduledoc "Renders a version 1 JSON index as a self-contained HTML document."
  @external_resource "priv/viewer.html"
  @template File.read!("priv/viewer.html")

  def render(json) do
    case JSON.decode!(json) do
      %{"version" => 1, "project" => project, "modules" => modules}
      when is_binary(project) and is_list(modules) ->
        unless Enum.all?(modules, &valid_module?/1),
          do: raise(ArgumentError, "invalid module record")

        # Even a literal closing script tag in a file name must remain data.
        String.replace(@template, "__INDEX__", fn _ -> String.replace(json, "<", "\\u003c") end)

      _ ->
        raise ArgumentError, "expected a Visa version 1 project index"
    end
  end

  defp valid_module?(%{
         "name" => name,
         "file" => file,
         "line" => line,
         "imports" => imports,
         "functions" => functions
       }) do
    is_binary(name) and is_binary(file) and is_integer(line) and is_list(imports) and
      Enum.all?(imports, &is_binary/1) and is_list(functions) and
      Enum.all?(functions, fn
        %{"name" => n, "arity" => a, "visibility" => v, "line" => l} ->
          is_binary(n) and is_integer(a) and v in ["public", "private"] and is_integer(l)

        _ ->
          false
      end)
  end

  defp valid_module?(_), do: false
end
