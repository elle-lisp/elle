(elle/epoch 22)
; audited: 2026-12-23
;; The one read of vm/config the module makes, which answers nil when a fence refuses it.
;; docs/stdlib/check/fence.md
;; docs/stdlib/check/overview.md

(fn []
  (defn setting [key]
    "What (vm/config KEY) holds, or nil when a mediator refuses the call with
     a :confined error. Raise every other error of the call."
    (let [[ok? v] (protect (vm/config key))]
      (cond
        ok? v
        (and (struct? v) (= :confined (get v :error))) nil
        true (error v))))

  {:setting setting})
