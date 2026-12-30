defmodule Visa.MixProject do
  use Mix.Project

  def project do
    [
      app: :visa,
      version: "0.1.0",
      elixir: "~> 1.18",
      escript: [main_module: Visa.CLI]
    ]
  end
end
