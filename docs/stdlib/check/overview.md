# check

<!-- audited: 2026-12-24 -->

The submodules behind [check.lisp](../../../lib/check.lisp): sources, forms, the walk, generators, cases, the shrinker and the runner.

[check.md](../check.md) holds what a caller of the module sees. This file
holds how the module divides.

| File | Purpose |
|------|---------|
| [errors.lisp](../../../lib/check/errors.lisp) | The errors the module raises, each from one constructor, and the checks of an argument that raise `:argument-error` |
| [source.lisp](../../../lib/check/source.lisp) | The recording source behind `draw`, the record it keeps of draws and calls, the replay of one choice sequence, and the splice that varies one generator call |
| [form.lisp](../../../lib/check/form.lisp) | The form a case is kept in, its choices: the replay, which of two forms is simpler, and each edit the walk and the shrinker make, named by draw |
| [random.lisp](../../../lib/check/random.lisp) | The SplitMix64 stream, the chooser it feeds, which decides on edges, weights, lengths and numbers, and the random sources that take each choice from a chooser |
| [walk.lisp](../../../lib/check/walk.lisp) | The depth-first walk over every choice sequence up to a size, as the next source after each case |
| [slots.lisp](../../../lib/check/slots.lisp) | The draws that have edges in the phase of pairs: the edges of each, and a number for each edge |
| [pairs.lisp](../../../lib/check/pairs.lisp) | The [pairs of edges](pairs.md): the pairs no tested case held, the chooser that aims a case at one of them, and the pairs that wait after a skip |
| [gen.lisp](../../../lib/check/gen.lisp) | The generators, each a function of `draw`, `assume` and the `:check/skip` signal it emits |
| [reflect.lisp](../../../lib/check/reflect.lisp) | The `:Reflect` trait of a generator: its way back from a value to choices, or the name of the part that has none, and the replay that checks a `check:reflective` |
| [back.lisp](../../../lib/check/back.lisp) | The way back of each generator of [gen.lisp](../../../lib/check/gen.lisp): a function of a value that answers its choices, or nil |
| [data.lisp](../../../lib/check/data.lisp) | The [generators of data](data.md), each built from the generators of [gen.lisp](../../../lib/check/gen.lisp) |
| [float.lisp](../../../lib/check/float.lisp) | The generator of floats: the fields of a double, drawn in an order where a smaller choice makes a simpler float, and the way back from a float to those choices |
| [cluster.lisp](../../../lib/check/cluster.lisp) | The grapheme cluster a case draws: the kinds of code point, the states of UAX #29, the draws of one cluster, and the draws that make a run of code points |
| [text.lisp](../../../lib/check/text.lisp) | The [generators of text](text.md): strings, grapheme clusters, code points and keywords, each with its way back |
| [value.lisp](../../../lib/check/value.lisp) | The generator of a value of any kind: the leaf and the container that `check:recursive` nests |
| [pace.lisp](../../../lib/check/pace.lisp) | The yield a run takes at its fixed places, from a fiber that can reach the scheduler, which lets a timer bound [the time of a run](time.md) |
| [case.lisp](../../../lib/check/case.lisp) | A case: the value a generator makes from a source, whether the property passes, fails or skips on it, each run in a fiber of its own, the kind that names [the same failure](failure.md), the fiber that withholds a `:deny` set, and the calls of its functions |
| [edits.lisp](../../../lib/check/edits.lisp) | The shrinker's search for edits of several draws at once: joined, sorted and merged elements, a deleted index, swapped calls, a hoisted call, two draws lowered at a ratio, and a lowered draw with later draws deleted |
| [shrink.lisp](../../../lib/check/shrink.lisp) | The shrinker: its steps, each a function of the case it holds and one draw, the sweeps that run them, and the candidates that ran |
| [explain.lisp](../../../lib/check/explain.lisp) | The explanation of a shrunk case: each part varied by a splice, and the path of each part whose value does not matter |
| [settings.lisp](../../../lib/check/settings.lisp) | The one read of `vm/config` that the options, the store and the runner share, which answers nil when [a fence](fence.md) refuses it |
| [options.lisp](../../../lib/check/options.lisp) | The options `run` and `assert` take: each default, the checks that refuse a bad option with `:argument-error`, and the case of each example |
| [store.lisp](../../../lib/check/store.lisp) | A property's key, the stored cases `(vm/config :check-cases)` names for it, and the line that reports a new case |
| [classes.lisp](../../../lib/check/classes.lisp) | The [classes of cases](classes.md): `classify`, `cover` and the `:check/class` signal they emit, the count of each class over a search, and each cover the counted cases do not meet |
| [search.lisp](../../../lib/check/search.lisp) | The search over phases of sources: a phase, the phases of a replay, and the loop that tests each case until one fails or a phase gives up, and tallies the classes of a counted phase |
| [run.lisp](../../../lib/check/run.lisp) | `run`, `assert`, `enumerate` and `sample`, each a search over phases |

A source answers each draw with a chooser: a function of the draw's bound and
bias that answers its choice. The bias is nil, the array of the draw's edges,
the struct `source:weighted` makes of its weights, `:length` for the length
of a repeated draw, or a struct that holds the edges of a number draw as `:number`. A replay's chooser answers the next choice of its
sequence, and ignores the bias.

A random source's chooser reads the bits of the choice from the stream, the
most significant first, and reads again while they name the bound or more. It
decides on an edge from other bits of the stream. For weights it reads a
choice below their sum, and answers the index whose weight holds that choice,
counting the weights in order. So weights that are all 1 draw as the bound
alone does. For a length it decides on an edge, then reads a width and a
choice below it, under the cap of its case ([random lengths](lengths.md)).
For a number draw it can answer near an earlier choice
([random integers](integers.md)), so it keeps the choices of the number draws
it answered, by bound. Each random case has a chooser of its own, and so has
each random variation of `:explain`. The choosers of one phase, or of one
explanation, read one stream.

The choosers of the pairs of edges read one stream of their own. The bias of a
draw says which edges it has, and the chooser notes the edge it answers. The
phase runs the generator alone with that chooser, and the case it tests is a
replay of the choices the run recorded. So the record keeps no edges, and a case
of this phase is a replay as any other.

The random sources of a phase count the cases they make, and the chooser
reads the cap of each draw from that count; a chooser of `:explain` counts
no case, and its cap stays at `hi - lo`.

A repeated draw makes one draw closure for its elements. The closure shares
its source's chooser, record and `:Check` trait, but it does not capture
itself. A callback can keep the draw after the case ends; a discarded case
can release its source without first invalidating the draw.

The record keeps one array per field, with one entry per draw: the bound and
the choice. One more array holds, for the draw that chose the length of a
repeated draw, the `[first end]` of each element: the index of its first draw,
and of the first draw after it. The record also holds `:calls`, the log of
each generated function made with the source's `draw`, in the order the
functions were made. A record holds each log as it stands when the record is
taken.

The source also keeps a span for each generator call that drew: the index of
its first draw and of the first draw after it. Two neighboring spans are
inside the same calls when each other span contains both or neither, and the
shrinker swaps only such a pair. The source keeps no generator, since a
generator can hold a function that holds the source's `draw`.

A splice replays a case, but answers the draws of one generator call from
another chooser, and answers the draws after that call from the choices after
its span. A recording source can take a watch, which it tells when each call
starts and returns. The splice names its call by its span: of the calls that
start at the span's first draw, it counts from the outside, and it does not
count a call that returns before it draws. The code before the call's first
draw replays the same choices, so it starts the same calls in the same order.

[form.lisp](../../../lib/check/form.lisp) alone knows how a case is kept. The
walk and the shrinker name a draw by its index, and ask the form for the case
each edit makes, as [shrinking a case](shrink.md) lists. A form never runs a
generator, so a candidate it makes answers its draws only when the shrinker
runs it.

A source's `draw` carries the trait `:Check`, whose method `:log` adds a new
log to the record and answers it. A generated function opens its log through
the `draw` it was made with, so its calls reach the record of its case. This
also holds for a function made as an element of a repeated draw.

[gen.lisp](../../../lib/check/gen.lisp) declares `:check/skip`, and
[classes.lisp](../../../lib/check/classes.lisp) declares `:check/class`,
because a literal `emit` needs the signal's bit when its file
compiles. A case runs the generator and the property each in a fiber whose
mask catches both signals and `:error`, and it looks the bits up when it
makes the fiber. The case keeps what each `:check/class` signal carried as
its marks, and a search tallies the marks of each case a counted phase
passes.

A generator that reflects carries the trait `:Reflect`, whose method
`:reflect` is its way back: a function of a value that answers the choices of
a case that makes it, or nil ([reflecting a value](reflect.md)). A generator
built from a part with no way back carries the name of that part as `:lacks`
instead, so `check:reflect` raises for every value.
[gen.lisp](../../../lib/check/gen.lisp) attaches the way back that
[back.lisp](../../../lib/check/back.lisp) holds for each of its generators.
The way back of a `check:reflective` replays the choices its `back` answers
as a case, so [reflect.lisp](../../../lib/check/reflect.lisp) takes the
case module.

A search runs phases in turn. A phase answers the source of its next case from
the case before, and may bound how many cases pass and how many skip. The
enumeration, the pairs of edges, the random cases and a replay are each a phase.
`enumerate` and `sample` search one phase, and `run` searches a replay alone or
the other three. The stored cases and the examples of a run are each one more
phase of replays, in front of the enumeration.

A submodule takes the submodules it needs as arguments, and
[check.lisp](../../../lib/check.lisp) makes one of each, as below. Two loads
of one file build two values. A random source and a replay from two loads of
[source.lisp](../../../lib/check/source.lisp) hand a generator two compiled
`draw` functions, and its call site then runs three times slower on the JIT.

```lisp
(def errors ((import "std/check/errors")))
(def source ((import "std/check/source") :errors errors))
(def form ((import "std/check/form") :source source))
(def random ((import "std/check/random") :source source))
(def walk ((import "std/check/walk") :form form))
(def case ((import "std/check/case")))
(def slots ((import "std/check/slots")))
(def pairs
  ((import "std/check/pairs") :source source :random random :case case
                              :slots slots))
(def reflect
  ((import "std/check/reflect") :errors errors :source source :case case))
(def back ((import "std/check/back") :errors errors :reflect reflect))
(def gen
  ((import "std/check/gen") :errors errors :source source :reflect reflect
                            :back back))
(def data
  ((import "std/check/data") :errors errors :gen gen :reflect reflect
                             :back back))
(def float
  ((import "std/check/float") :errors errors :gen gen :reflect reflect
                              :back back))
(def cluster ((import "std/check/cluster")))
(def text
  ((import "std/check/text") :errors errors :cluster cluster :reflect reflect))
(def value
  ((import "std/check/value") :errors errors :gen gen :data data :float float
                              :text text))
(def pace ((import "std/check/pace")))
(def edits ((import "std/check/edits") :form form :source source))
(def shrink
  ((import "std/check/shrink") :form form :source source :case case
                               :edits edits :pace pace))
(def explain
  ((import "std/check/explain") :source source :random random :case case
                                :pace pace))
(def settings ((import "std/check/settings")))
(def options
  ((import "std/check/options") :errors errors :reflect reflect
                                :settings settings))
(def store ((import "std/check/store") :settings settings))
(def classes ((import "std/check/classes") :errors errors))
(def search
  ((import "std/check/search") :source source :case case :classes classes
                               :pace pace))
(def run
  ((import "std/check/run") :errors errors :settings settings
                            :options options :store store :source source
                            :random random :walk walk :pairs pairs :case case
                            :search search :shrink shrink :explain explain
                            :pace pace))
(assert (= [0 1 2] (run:enumerate (gen:int 0 9) 2)))
(assert (= [(bytes) (bytes 0)] (run:enumerate (data:bytes 1) 1)))
(assert (= [0.0] (run:enumerate (float:float) 0)))
(assert (= [0.0 1.0] (run:enumerate (float:float 0.0 1.0) 1)))
(assert (= ["" "a"] (run:enumerate (text:string 1) 1)))
(assert (= [nil false []] (run:enumerate (value:value) 1)))
(assert (= [4 1] (reflect:reflect (gen:tuple (gen:int 0 9) (gen:bool)) [4 true])))
(assert (= [1 0 0] (reflect:reflect (float:float) 1.0)))
(assert (= [1 0 0 0] (reflect:reflect (text:string 1) "a")))
(def src (source:replay [1]))
(def f ((gen:function (gen:bool)) (src :draw)))
(assert (= true (f :x)))
(assert (= [[[[:x] true]]] (((src :record)) :calls)) "the record holds the call")
```
