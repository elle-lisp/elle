# What the verifier refuses

<!-- audited: 2026-12-01 -->

The instructions of the region IR that have no rule yet, and why the verifier refuses each one.

[The region IR](ir.md) refuses each count instruction, each slot instruction,
and those that store or allocate by a run-time tag. [The facts](facts.md)
gives every other kind a rule, but for the kinds below, and
[the principles](principles.md) refuse a kind with no rule. A refused kind
gives `next` and `use` alone ([the points](points.md)), and the function
records the refusal.

| Kind | Why |
|------|-----|
| LoadCapture, StoreCapture | each checks at run time whether the entry is a cell |
| LoadCaptureRaw at an index past the capture count | it reads a local slot |
| Get | it dispatches on the container's tag |
| LoadResumeValue | an Emit's resume block takes the resume value as its parameter |
| CallArrayMut, TailCallArrayMut, ArrayMutExtend | a spliced call passes arguments at positions the IR does not hold |
| PushParamFrame, PopParamFrame | no rule says what a parameter frame holds |
| Eval whose environment register no Const of nil writes | the code it evaluates is a callee whose signature the compiler cannot read ([the ownership rules](ownership.md)) |
| Call to a native with no declaration: no `:spec`, and no `:by-type` signature for the type proven of its first argument | [signatures](signature.md) refuse it |
| Call whose callee is a register | the callee is a value whose signature the verifier cannot read ([signatures](signature.md)), and a call to a parameter waits for the choice it names ([indirect](indirect.md)) |
| Call to a closure that no claim names | no signature says what the call does with its arguments or its result ([the verifier](verifier.md)) |
| StoreCaptureCell, a call at a resumed parameter, or a call to a native that takes a value out and does not return it, with no `:out` | the value it takes out has no register for a Release to name ([the region IR](ir.md)) |

A refusal is `[what p]`: `what` is the kind, or the native's name for a call to
a native with no declaration.

## The module

`refusal` answers what refuses a node of a function, or nil, given a struct
from each register to the node that writes it, the unit's closure constants
and the callees the claims cover. `kinds` is the set of kinds it refuses
whatever their fields:

```lisp
(fn []
  (def {:fence fence} ((import "../spec.md")))
  (def {:native native} ((import "./form.md")))
  (def {:callee-of callee-of :native-name native-name :declared declared} ((import "./callees.md")))

  ; The kinds the region IR refuses, and the kinds this document refuses whatever their fields.
  (def kinds
    |:incref-region :decref-region :incref-value-region :decref-value-region :decref-cell-region
     :decref-postponed :adopt-region :adopt-cell-region :adopt-into-activation :free-region-group
     :assert-region-matches :load-local :store-local :put :del :intr-push :intr-string-push
     :intr-bytes-push :load-capture :store-capture :get :load-resume-value :call-array-mut
     :tail-call-array-mut :array-mut-extend :push-param-frame :pop-param-frame|)

  (defn refusal [fun writer constants claimed node]
    "The kind or the native's name that refuses NODE of FUN, or nil, under the CLAIMED callees."
    (def kind (get node :kind))
    (def env (get writer (get node :env)))
    (cond
      (has? kinds kind) kind
      (= kind :load-capture-raw) (when (>= (get node :index) (length (get fun :captures))) kind)
      (= kind :eval) (unless (and (= (get env :kind) :const) (nil? (get env :value))) kind)
      (= kind :store-capture-cell) (unless (has? node :out) kind)
      (has? |:call :suspending-call :tail-call| kind)
        (let [f (callee-of fun writer constants node)
              name (native-name f)
              spec (declared f)]
          (cond
            (and name (nil? spec)) name
            ; A call at a resumed parameter takes the fiber value's old payload out.
            (and spec (not (has? node :out))
                 (any? (fn [m] (= m :resumed)) (concat (get spec :params) [(get spec :rest)])))
              kind
            ; A register holds a callee whose signature the verifier cannot read.
            (not (or (string? f) (array? f))) kind
            ; A closure no claim names has no signature.
            (and (nil? name) (not (any? (fn [c] (= c f)) claimed))) kind
            true nil))
      true nil))

  (def refusals (fence 'refusals
    :doc "Each refused kind, a slot read, an eval that passes an environment, an undeclared native or one with no declaration for its argument's proven type, a value taken out with no out register, a register callee and a closure no claim names are refused, and nothing else."
    :facts [:get nil :load-capture-raw nil :eval "first" nil :decref-region nil
            :store-capture-cell nil :call nil :call :call :tail-call :call nil nil "first"]
    :check (fn [want]
             (def writer {0 {:kind :const :value nil} 1 {:kind :param :index 0}
                          2 {:kind :value-const :value (get (native "first") :fn)}
                          3 {:kind :value-const :value (get (native "%push-array-mut") :fn)}
                          5 {:kind :value-const :value (get (native "fiber/resume") :fn)}
                          6 {:kind :call :dst 6 :func 3 :args [1 0]}
                          8 {:kind :make-closure :dst 8 :closure-id 2}
                          10 {:kind :make-closure :dst 10 :closure-id 3}
                          9 {:kind :list :dst 9 :head 0 :tail 0}})
             (def nodes [{:kind :get :dst 4 :obj 1 :key 0}
                         {:kind :load-capture-raw :dst 4 :index 0}
                         {:kind :load-capture-raw :dst 4 :index 1}
                         {:kind :eval :dst 4 :expr 1 :env 0}
                         {:kind :eval :dst 4 :expr 1 :env 1}
                         {:kind :call :dst 4 :func 2 :args [1]}
                         {:kind :tail-call :dst 4 :func 3 :args [1 0]}
                         {:kind :decref-region :region-id 0}
                         {:kind :list :dst 4 :head 0 :tail 1}
                         {:kind :store-capture-cell :cell 1 :value 0}
                         {:kind :store-capture-cell :cell 1 :value 0 :out 4}
                         {:kind :call :dst 4 :func 5 :args [1]}
                         {:kind :suspending-call :dst 4 :func 5 :args [1] :out 6}
                         ; A parameter, a call's result, a block parameter, a closure the claims
                         ; cover and one they do not.
                         {:kind :call :dst 4 :func 1 :args [0]}
                         {:kind :call :dst 4 :func 6 :args [1]}
                         {:kind :tail-call :dst 4 :func 7 :args [1]}
                         {:kind :call :dst 4 :func 10 :args [1]}
                         {:kind :call :dst 4 :func 8 :args [1]}
                         ; first on a list a List makes, and on a call's result, whose type no step proves.
                         {:kind :call :dst 4 :func 2 :args [9]}
                         {:kind :call :dst 4 :func 2 :args [6]}])
             (= want (->array (map (fn [n] (refusal {:captures ['a]} writer @[] [[:closure 2]] n)) nodes))))))

  {:refusal refusal :kinds kinds :fences [refusals]})
```
