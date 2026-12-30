defmodule Visa.Parser.Elixir do
  @moduledoc "Static Elixir declarations. No evaluation or macro expansion."
  @behaviour Visa.Parser

  @impl true
  def extensions, do: [".ex", ".exs"]

  @impl true
  def parse(source, file) do
    ast = Code.string_to_quoted!(source, file: file)

    walk(ast, %{name: nil, aliases: %{}, top: true}, %{modules: [], imports: [], functions: []}).modules
    |> Enum.sort_by(& &1.line)
  end

  # Only declarations in the same block share changes to the alias table.
  defp walk({:__block__, _, forms}, env, acc) do
    {_, result} =
      Enum.reduce(forms, {env, acc}, fn form, {scope, state} ->
        {aliases(form, scope), walk(form, scope, state)}
      end)

    result
  end

  defp walk({:defmodule, meta, [target, [do: body]]}, env, acc) do
    case module_name(target, env) do
      nil ->
        acc

      name ->
        inner = walk(body, %{env | name: name, top: true}, %{acc | imports: [], functions: []})

        record = %{
          name: name,
          line: meta[:line],
          imports: Enum.sort(Enum.uniq(inner.imports)),
          functions: inner.functions |> Enum.reverse() |> Enum.uniq_by(&{&1.name, &1.arity})
        }

        %{acc | modules: [record | inner.modules]}
    end
  end

  defp walk({:quote, _, _}, _, acc), do: acc

  defp walk({:import, _, [target | _]}, %{name: name} = env, acc) when name != nil do
    case resolve(target, env) do
      nil -> acc
      imported -> %{acc | imports: [imported | acc.imports]}
    end
  end

  defp walk({kind, meta, [head | body]}, %{top: true} = env, acc)
       when kind in [:def, :defp, :defdelegate] do
    functions =
      for {name, arity} <- signatures(head) do
        %{
          name: name,
          arity: arity,
          visibility: if(kind == :defp, do: "private", else: "public"),
          line: meta[:line]
        }
      end

    walk(body, %{env | top: false}, %{acc | functions: functions ++ acc.functions})
  end

  defp walk({_, _, args}, env, acc) when is_list(args), do: walk(args, %{env | top: false}, acc)
  defp walk({_, value}, env, acc), do: walk(value, env, acc)
  defp walk(list, env, acc) when is_list(list), do: Enum.reduce(list, acc, &walk(&1, env, &2))
  defp walk(_, _, acc), do: acc

  defp signatures({:when, _, [head | _]}), do: signatures(head)

  defp signatures({name, _, args}) when is_atom(name) and name != :unquote do
    args = args || []
    max = length(args)
    defaults = Enum.count(args, &match?({:\\, _, _}, &1))
    for arity <- max..(max - defaults)//-1, do: {Atom.to_string(name), arity}
  end

  defp signatures(_), do: []

  defp aliases({:alias, _, [{{:., _, [prefix, :{}]}, _, items}]}, env) do
    Enum.reduce(items, env, fn item, scope ->
      put_alias(scope, join(resolve(prefix, env), resolve(item, %{env | aliases: %{}})), nil)
    end)
  end

  defp aliases({:alias, _, [target | options]}, env) do
    as =
      case options do
        [opts] when is_list(opts) ->
          case Keyword.get(opts, :as) do
            {:__aliases__, _, [key]} -> key
            _ -> nil
          end

        _ ->
          nil
      end

    put_alias(env, resolve(target, env), as)
  end

  defp aliases({:defmodule, _, [{:__aliases__, _, [first | _]}, _]}, %{name: parent} = env)
       when parent != nil and is_atom(first) and first != Elixir do
    put_alias(env, join(parent, to_string(first)), first)
  end

  defp aliases(_, env), do: env

  defp put_alias(env, nil, _), do: env

  defp put_alias(env, name, key) do
    key = if key, do: to_string(key), else: List.last(String.split(name, "."))
    %{env | aliases: Map.put(env.aliases, key, name)}
  end

  defp module_name({:__aliases__, _, [first | _] = parts}, %{name: parent})
       when parent != nil and is_atom(first) and first != Elixir, do: join(parent, parts(parts))

  defp module_name(target, env), do: resolve(target, env)

  defp resolve({:__MODULE__, _, _}, env), do: env.name
  defp resolve({:__aliases__, _, [Elixir | rest]}, _), do: parts(rest)

  defp resolve({:__aliases__, _, [first | rest]}, env) do
    base =
      if is_atom(first),
        do: Map.get(env.aliases, to_string(first), to_string(first)),
        else: resolve(first, env)

    join(base, parts(rest))
  end

  defp resolve(atom, _) when is_atom(atom) and not is_nil(atom), do: inspect(atom)
  defp resolve(_, _), do: nil

  defp parts(list), do: if(Enum.all?(list, &is_atom/1), do: Enum.join(list, "."))
  defp join(nil, _), do: nil
  defp join(_, nil), do: nil
  defp join(base, ""), do: base
  defp join(base, suffix), do: base <> "." <> suffix
end
