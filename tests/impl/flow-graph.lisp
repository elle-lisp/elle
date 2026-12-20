(elle/epoch 22)
; audited: 2026-12-20
; fn/cfg renders a closure's own function, as compile/lir answers it, as DOT or Mermaid text.
; docs/spec/form.md
;
; fn/cfg reads the data form, so each instruction and terminator compile/lir
; names appears in the text by its kind. A renderer that read anything else
; would draw a graph of code the closure does not run.

(defn own [f]
  "F's own function, in the data form."
  (get (compile/lir f) 0))

(defn names-every-kind [f text]
  "Assert that TEXT names the kind of every instruction and terminator of F."
  (each b in (get (own f) :blocks)
    (each i in (get b :instrs)
      (assert (string/contains? text (string (get i :kind)))
              (string "the text names the instruction kind " (get i :kind))))
    (assert (string/contains? text (string (get (get b :term) :kind)))
            (string "the text names the terminator kind "
                    (get (get b :term) :kind)))))

(defn branchy [x]
  (if x (+ x 1) 2))

; ── DOT ─────────────────────────────────────────────────────────────

(def dot (fn/cfg branchy :dot))
(assert (string/starts-with? dot "digraph {") "a DOT graph opens a digraph")
(assert (string/ends-with? dot "}\n") "and closes it")
(assert (string/contains? dot "shape=record") "each block is a record")
(assert (string/contains? dot (string "block" (get (own branchy) :entry)))
        "the entry block is a node")
(assert (string/contains? dot "->") "a branch draws edges")
(names-every-kind branchy dot)

(def fun (own branchy))
(assert (string/contains? dot (string "locals:" (length (get fun :slots))))
        "the header counts the function's local slots")
(def placed
  (find (fn [i] (not (nil? (get i :at))))
        (mapcat (fn [b] (get b :instrs)) (get fun :blocks))))
(assert (not (nil? placed)) "some instruction of branchy has a position")
(def [line col] (get placed :at))
(assert (string/contains? dot (string "@" line ":" col))
        "an instruction with a position shows @line:col")
(def written
  (find (fn [i] (not (nil? (get i :dst))))
        (mapcat (fn [b] (get b :instrs)) (get fun :blocks))))
(assert (string/contains? dot (string "dst=" (get written :dst)))
        "an instruction shows each field as key=value")

; ── Labels ──────────────────────────────────────────────────────────

(defn my-fn-1 [x]
  (+ x 1))
(assert (string/contains? (fn/cfg my-fn-1 :dot) "my-fn-1")
        "a defn labels by its name")
(assert (string/contains? (fn/cfg (fn [x]
                                    "Does stuff."
                                    (+ x 1)) :dot) "Does stuff.")
        "an anonymous function labels by its docstring")
(defn my-fn-2 [x]
  "Does stuff."
  (+ x 1))
(assert (string/contains? (fn/cfg my-fn-2 :dot) "my-fn-2")
        "a documented defn labels by its name")
(assert (= "my-fn-2" (fn/cfg-label (own my-fn-2)))
        "fn/cfg-label reads a data-form function's name")
(assert (= "anonymous" (fn/cfg-label (own (fn [x] x))))
        "a function with no name and no docstring is anonymous")

; ── Mermaid ─────────────────────────────────────────────────────────

(def mmd (fn/cfg branchy))
(assert (string/starts-with? mmd "flowchart") "Mermaid is the default")
(assert (= mmd (fn/cfg branchy :mermaid)) "and the same as asking for it")
(assert (string/contains? mmd "classDef") "the flowchart defines its classes")
(assert (string/contains? mmd "-->") "a branch draws edges")
(assert (string/contains? mmd "{\"") "a branching block is a diamond")
(assert (string/contains? mmd "([\"") "a returning block is a stadium")
(names-every-kind branchy mmd)

; ── Refusals ────────────────────────────────────────────────────────

(defn refused [thunk]
  "The error THUNK signals, or nil where it returns."
  (let [[ok? err] (protect (thunk))]
    (if ok? nil err)))

(assert (not (nil? (refused (fn [] (fn/cfg branchy :png)))))
        "an unknown format is refused")
(assert (not (nil? (refused (fn [] (fn/cfg branchy :dot :extra)))))
        "a second format is refused")
(assert (= :type-error (get (refused (fn [] (fn/cfg 42))) :error))
        "a target that is no closure is refused")
(assert (= :type-error (get (refused (fn [] (fn/cfg (fiber/new (fn [] 42) 0))))
                            :error))
        "a fiber is refused, since it is no closure")

(println "flow-graph: ok")
