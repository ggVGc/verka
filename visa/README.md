# Visa

Visa indexes an Elixir project and turns the saved index into a standalone,
interactive HTML file. It requires Elixir 1.18 or newer and has no dependencies.

## Run

From this directory, build the executable and try it on a neighboring project.

```sh
mix escript.build
./visa parse ../styra-web project.json
./visa render project.json project.html
```

Open `project.html` in a browser with JavaScript enabled. Search for a module,
follow incoming or outgoing imports, and filter functions by visibility.
Dashed boxes mark imports absent from the index. The page embeds the index,
scripts and styles, so you can move it to another machine and view it offline.

Pass any project directory to `parse`. The scanner reads `.ex` and `.exs`
files recursively in path order, including tests and scripts. It skips symlinks,
hidden directories, `deps`, `_build`, `node_modules`, `cover` and `tmp`.
A syntax error stops the scan with a diagnostic before writing the index.

## Index format

Each module declaration has a project-relative file path, a one-based line
number, functions and a list of distinct imported module names. An import points
from the module containing the declaration to the named target. For example,
this module imports both a project module and a standard library module.

```json
{
  "version": 1,
  "project": "bookshop",
  "modules": [
    {
      "name": "Bookshop.Catalog",
      "file": "lib/catalog.ex",
      "line": 1,
      "functions": [
        {"name": "find", "arity": 1, "visibility": "public", "line": 5}
      ],
      "imports": ["Bookshop.Inventory", "String"]
    }
  ]
}
```

The parser reads syntax without compiling or running the project. It records
direct `def`, `defp` and `defdelegate` declarations, keeps the first line for
each name and arity, and includes the arities created by default arguments.
Nested modules have separate records. Explicit imports inside functions count
toward the enclosing module. Import filters such as `only:` do not affect edges.

This is a static view. The parser skips quoted code and does not expand macros,
evaluate dynamic module names or infer imports introduced by `use`. Aliases,
`require` and remote calls alone do not create edges.

## Extend and test

Implement the `Visa.Parser` behaviour with `extensions/0` and
`parse(source, relative_path)`. Return module records with atom keys as defined
in the behaviour. The scanner adds the file path. Pass adapters to
`Visa.scan("path/to/project", [Visa.Parser.Elixir, MyParser])`. The last
adapter registered for an extension wins. Update the default adapter list in
`lib/visa.ex` to enable it in the CLI.

Run `mix test` and `mix format --check-formatted`. Rebuild the executable after
changing the parser or the embedded template in `priv/viewer.html`.
