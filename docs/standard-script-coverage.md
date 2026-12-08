# Standard Ren'Py script coverage

The source grammar targets Ren'Py 8.6.2, build `8.6.2.26112614`. The reference
files below are from the SDK at `/Applications/renpy-sdk`. The typed tree
preserves the original syntax, including dialogue and Python literal spelling.
Embedded Python uses the SDK's Python 3.12 grammar, including the legacy forms
Ren'Py accepts during compilation.

## Supported families

| Family | Source forms | Reference |
| --- | --- | --- |
| Flow | `if`/`elif`/`else`, `IF`/`ELIF`/`ELSE`, `while`, `pass`, `return` | `renpy/parser.py` |
| Labels | Global/local labels, optional parameter signatures, `/`, bare `*`, `*args`, `**kwargs`, defaults, `hide`, empty bodies | `renpy/parser.py` |
| Calls and jumps | Label and expression targets, optional `pass`, arguments, `from` labels | `renpy/parser.py` |
| Menus | Optional label/arguments, narrator or speaker captions, choice arguments/conditions, `set`, `with`, nested script bodies | `renpy/parser.py` |
| Dialogue | Narrator, speaker expressions, image attributes, negative attributes, temporary `@` attributes, `nointeract`, `with`, `id`, arguments, raw/backtick/triple literals | `renpy/parser.py` |
| Monologue directives | `rpy monologue none`, `single`, `double`; block-local mode affects validation without rewriting literal contents | `renpy/parser.py`, `renpy/lexer.py` |
| Declarations | `define`/`default`, signed priority, dotted stores, `define` indices and `=`/`+=`/`\|=` | `renpy/parser.py` |
| Initialization | `init offset`, `init` blocks, inline `init` statements and nesting, `init label` | `renpy/parser.py` |
| Python | `$` statements and `python` suites, ordered `early`/`hide`/`in` options, init and translation variants | `renpy/parser.py` |
| Visual statements | `scene`, `show`, `hide`, `with`, `show layer`, `camera`, image-expression definitions; image names/expressions, `as`, `at`, `onlayer`, `zorder`, `behind`, transitions | `renpy/parser.py` |
| Animation and Transformation Language | Named transforms, inline media and image blocks, timed interpolation, splines, events, `contains`, `choice`, `parallel`, repeats, comma-separated commands | `renpy/atl.py`, `renpy/parser.py` |
| Audio | `play`/`queue`/`stop` music, sound and named channels; operation-specific clauses; `voice`, `voice sustain`, `pause` | `renpy/common/000statements.rpy`, `renpy/common/00voice.rpy` |
| Window and NVL | `window show`/`hide`/`auto`, auto show/hide variants, `nvl show`/`hide`/`clear` | `renpy/common/000window.rpy`, `renpy/common/00nvl_mode.rpy` |
| Screen invocations | `show`/`call`/`hide screen`, expression targets, `pass`, arguments, transitions/layers and operation-specific clauses | `renpy/common/000statements.rpy` |
| Screen Language 2 | Screen definitions, built-in displayables and properties, variants, control flow, embedded Python, `use`, `transclude`, and inline ATL | `renpy/parser.py`, `renpy/sl2/` |
| Layered images | `layeredimage`, attributes, groups, nested conditional layers, `when` expressions, inline displayables and ATL | `renpy/common/00layeredimage_ren.py` |
| Test language | `testcase`, nested `testsuite`, parameters, hooks, expression-based actions and selectors, waits, conditional branches, loops, and embedded Python | `renpy/test/testparser.py` |
| Styles | Inline and block styles, `is`, `clear`, `take`, `del`, `variant`, properties; upstream property names and state prefixes | `renpy/parser.py`, `scripts/generate_styles.py` |
| Translations | Script blocks, `old`/`new` Python string literals, Python and style forms | `renpy/parser.py` |
| Python directives | `rpy python` future names and historical `3` directive | `renpy/parser.py` |

Ren'Py's parameter and keyword-argument names are validated using its own name
rules, which differ from Python function syntax. Explicit wrappers, transitions,
local names, priorities and clause order remain in source form. Compile-time
conditionals are preserved without evaluating their branches.

Python suites adjust structural indentation while protecting physical lines
inside literals. This preserves the source values of multiline strings. Python
formatting and general line wrapping are separate future capabilities.

`define` indices must be valid Python expressions, including tuple indices.
Although the reference parser initially records arbitrary text, the runtime
compiles the index in `eval` mode (`renpy/ast.py`); bare slice text such as
`1:3` is therefore rejected rather than accepted as a valid subscript.

## Project-defined syntax

The CLI discovers direct `renpy.register_statement` and
`renpy.statements.register` calls with literal names and block modes in
`python early` suites in loose `.rpy` files. Registrations become active for
later files in Ren'Py's script load order. This includes registrations that
replace a built-in prefix. The formatter copies matching statements, comments,
continuations, and any indented body verbatim. If an opaque statement is
indented, the formatter preserves the file's existing script indents and still
formats standard statement spacing.

Discovery uses source inspection. Detected computed, conditional, indirect, or
unsupported registrations produce a diagnostic for affected later files.
Callbacks that consume sibling statements, registrations hidden behind
arbitrary Python, and registrations from compiled scripts, archives, explicitly
loaded modules, or `_ren.py` files are outside this discovery pass.

Screen displayables, style properties, and ATL warpers still use built-in
metadata. Ren'Py resolves project references and applies project-dependent
checks such as those for positional-only transform parameters and
`translate None` blocks.

The formatter normalizes indentation and trailing comment spacing within the
four embedded grammars. It preserves statement interiors, including multiline
expressions and literal spelling.

## Verification boundaries

The test suite checks production parsing/formatting, complete token recovery,
statement and block ownership, comments, literal/expression spelling, reparsing,
idempotence, diagnostics and CLI no-write failures. The optional read-only corpus
runner checks whole `.rpy` and `.rpym` files and supported excerpts without
rewriting the corpus.

The compatibility review used the installed SDK's host parser and Python compiler
to check the SDK scripts and focused syntax fixtures. These checks cover source
acceptance and formatting stability. Game execution and runtime configuration
remain separate from source parsing.
