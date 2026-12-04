(elle/epoch 22)
; audited: 2026-12-02
; Leek's rule of a Call, of each kind that runs as one, and of an Eval: the effect that enters a closure, or the run of a native.
; src/leek/rules.md

(fn [&opt natives]
  (def {:shape-of shape-of :function-of function-of} ((import "./heap")))
  (def {:call call :native-named native-named} ((import "./natives") natives))
  (def {:rule-of rule-of} ((import "./fibers") natives))

  (defn enter-or-call [s]
    "Run the call of the step S: the effect that enters the closure its callee
     points to, the rule of a native of a fiber, or nil once any other native
     it calls writes its result."
    (def f (s:use :func))
    (cond
      (= :closure (shape-of s:heap f))
        (let [fun (get (get s:frame :funs) (function-of s:heap f))
              args (s:uses :args)]
          (unless (= (length args) (get fun :params)) (s:stop :bad-operand))
          {:effect :enter
           :fun fun
           :args args
           :closure f
           :tail (= s:kind :tail-call)})
      (native-fn? f)
        (let [args (s:uses :args)
              rule (rule-of f)]
          (if (nil? rule) (s:write (call s f args)) (rule s args)))
      true (s:stop :no-rule)))

  (defn as-call [name fields]
    "A rule that runs the native NAME on the registers the step's FIELDS name,
     as a Call of that native does."
    (def f (native-named name))
    (fn [s] (s:write (call s f (->array (map s:use fields))))))

  {:call enter-or-call
   :tail-call enter-or-call
   :suspending-call enter-or-call
   :freeze (as-call "%freeze" [:src])
   :thaw (as-call "%thaw" [:src])
   :array-mut-push (as-call "%push-array-mut" [:array :value])
   :eval (fn [s] (s:stop :no-rule))})
