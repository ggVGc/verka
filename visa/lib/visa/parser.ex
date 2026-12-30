defmodule Visa.Parser do
  @moduledoc "A language adapter returns JSON-compatible module records for one source file."

  @type function_record :: %{
          required(:name) => String.t(),
          required(:arity) => non_neg_integer(),
          required(:visibility) => String.t(),
          required(:line) => pos_integer()
        }
  @type module_record :: %{
          required(:name) => String.t(),
          required(:line) => pos_integer(),
          required(:functions) => [function_record()],
          required(:imports) => [String.t()]
        }
  @callback extensions() :: [String.t()]
  @callback parse(String.t(), String.t()) :: [module_record()]
end
