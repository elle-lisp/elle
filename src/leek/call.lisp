(elle/epoch 19)
# audited: 2026-11-29
# Leek's rule of a Call and of a TailCall: the effect that enters a closure, or the run of a native.
# src/leek/overview.md

(fn []
  (def {:shape-of shape-of :function-of function-of} ((import "./heap")))
  (def {:call call} ((import "./natives")))

  (defn enter-or-call [s]
    "Run the call of the step S: the effect that enters the closure its callee
     points to, or nil once the native it calls writes its result."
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
      (native-fn? f) (s:write (call s f))
      true (s:stop :no-rule)))

  {:call enter-or-call :tail-call enter-or-call})
