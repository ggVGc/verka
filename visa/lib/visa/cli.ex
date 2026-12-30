defmodule Visa.CLI do
  @usage """
  Usage:
    visa parse PROJECT INDEX.json
    visa render INDEX.json OUTPUT.html
  """
  def main(args) do
    case args do
      ["parse", directory, path] ->
        index = Visa.scan(directory)
        File.write!(path, [JSON.encode!(index), "\n"])
        IO.puts("Indexed #{length(index.modules)} modules in #{path}")

      ["render", index, path] ->
        File.write!(path, Visa.HTML.render(File.read!(index)))
        IO.puts("Wrote #{path}")

      ["--help"] ->
        IO.puts(@usage)

      _ ->
        raise ArgumentError, @usage
    end
  rescue
    error in [
      File.Error,
      ArgumentError,
      SyntaxError,
      TokenMissingError,
      MismatchedDelimiterError,
      JSON.DecodeError
    ] ->
      IO.puts(:stderr, Exception.message(error))
      System.halt(1)
  end
end
