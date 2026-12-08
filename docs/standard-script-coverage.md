# Standard Ren'Py script coverage

The source grammar follows the adjacent `../renpy` checkout at `fb1843662`.
Statements preserve source syntax rather than Ren'Py's runtime AST expansion.
Python expressions, argument/default expressions, and suites are validated with
Ruff and retain their spelling. Dialogue literal tokens are never re-encoded.

## Supported families

| Family | Source forms | Reference |
| --- | --- | --- |
| Flow | `if`/`elif`/`else`, `IF`/`ELIF`/`ELSE`, `while`, `pass`, `return` | `renpy/parser.py:580–681`, `712–724` |
| Labels | Global/local labels, optional parameter signatures, `/`, bare `*`, `*args`, `**kwargs`, defaults, `hide`, empty bodies | `renpy/parser.py:333–450`, `1107–1126` |
| Calls and jumps | Label and expression targets, optional `pass`, arguments, `from` labels | `renpy/parser.py:726–777` |
| Menus | Optional label/arguments, narrator or speaker captions, choice arguments/conditions, `set`, `with`, nested script bodies | `renpy/parser.py:208–330`, `683–709` |
| Dialogue | Narrator, speaker expressions, image attributes, negative attributes, temporary `@` attributes, `nointeract`, `with`, `id`, arguments, raw/backtick/triple literals | `renpy/parser.py:1473–1612` |
| Monologue directives | `rpy monologue none`, `single`, `double`; block-local mode affects validation without rewriting literal contents | `renpy/parser.py:1189–1204`, `renpy/lexer.py:1004–1084` |
| Declarations | `define`/`default`, signed priority, dotted stores, `define` indices and `=`/`+=`/`\|=` | `renpy/parser.py:926–1006` |
| Initialization | `init offset`, `init` blocks, inline `init` statements and nesting, `init label` | `renpy/parser.py:1129–1186` |
| Python | `$` statements and `python` suites, ordered `early`/`hide`/`in` options, init and translation variants | `renpy/parser.py:1064–1104` |
| Visual statements | `scene`, `show`, `hide`, `with`, `show layer`, `camera`, image-expression definitions; image names/expressions, `as`, `at`, `onlayer`, `zorder`, `behind`, transitions | `renpy/parser.py:59–205`, `780–923` |
| Animation and Transformation Language | Named transforms, inline media and image blocks, timed interpolation, splines, events, `contains`, `choice`, `parallel`, repeats, comma-separated commands | `renpy/atl.py`, `renpy/parser.py:780–923`, `1009–1061` |
| Audio | `play`/`queue`/`stop` music, sound and named channels; operation-specific clauses; `voice`, `voice sustain`, `pause` | `renpy/common/000statements.rpy:58–491`, `renpy/common/00voice.rpy:605–666` |
| Window and NVL | `window show`/`hide`/`auto`, auto show/hide variants, `nvl show`/`hide`/`clear` | `renpy/common/000window.rpy:161–248`, `renpy/common/00nvl_mode.rpy:570–616` |
| Screen invocations | `show`/`call`/`hide screen`, expression targets, `pass`, arguments, transitions/layers and operation-specific clauses | `renpy/common/000statements.rpy:518–756` |
| Screen Language 2 | Screen definitions, built-in displayables and properties, variants, control flow, embedded Python, `use`, `transclude`, and inline ATL | `renpy/parser.py:1207–1224`, `renpy/sl2/` |
| Layered images | `layeredimage`, attributes, groups, conditional layers, `when` expressions, inline displayables and ATL | `renpy/common/00layeredimage_ren.py` |
| Test language | `testcase`, nested `testsuite`, parameters, hooks, actions and selectors, waits, conditions, control flow and embedded Python | `renpy/test/testparser.py` |
| Styles | Inline and block styles, `is`, `clear`, `take`, `del`, `variant`, properties; upstream property names and state prefixes | `renpy/parser.py:1367–1452`, `scripts/generate_styles.py` |
| Translations | Script blocks, paired `old`/`new` string expressions, Python and style forms, `None` language | `renpy/parser.py:1244–1364` |
| Python directives | `rpy python` future names and historical `3` directive | `renpy/parser.py:1455–1470` |

Ren'Py's parameter and keyword-argument names are validated using its own name
rules, which differ from Python function syntax. Explicit wrappers, transitions,
local names, priorities and clause order remain in source form. Compile-time
conditionals are preserved without evaluating their branches.

Python suites adjust structural indentation while protecting physical lines
inside literals. This preserves the source values of multiline strings. Python
formatting and general line wrapping are separate future capabilities.

`define` indices must be valid Python expressions, including tuple indices.
Although the reference parser initially records arbitrary text, the runtime
compiles the index in `eval` mode (`renpy/ast.py:2461`); bare slice text such as
`1:3` is therefore rejected rather than accepted as a valid subscript.

## Project-defined syntax

The parser uses built-in screen, style, and ATL metadata. Project code can
register extra statements, displayables, properties, and warper names. These
registrations are outside the formatter's grammar. A custom statement that
matches a built-in form can parse as that form. Runtime checks such as whether a
label, image, screen, store, channel, or variable exists belong to Ren'Py.

The formatter normalizes indentation and trailing comment spacing within the
four embedded grammars. It preserves statement interiors, including multiline
expressions and literal spelling.

## Verification boundaries

The test suite checks production parsing/formatting, complete token recovery,
statement and block ownership, comments, literal/expression spelling, reparsing,
idempotence, diagnostics and CLI no-write failures. The optional read-only corpus
runner checks whole `.rpy` and `.rpym` files and supported excerpts without
rewriting the corpus.

Independent review also executed extracted, unmodified Ren'Py parameter,
argument, call, name, image-component and string-decoding methods in a minimal
stub harness. This cross-checks grammar decisions; it does not execute games or
prove whole-program runtime equivalence.

The Student Transfer directory contains SDK downloads and checkout copies under
`tmp`, so corpus counts describe files examined rather than unique authored game
scripts. Rejection counts include custom statements, deferred languages and
intentionally invalid fixture files. Corpus acceptance is evidence alongside the
family-specific tests, not the definition of language coverage.
