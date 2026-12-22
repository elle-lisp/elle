(elle/epoch 22)
; audited: 2026-12-21
;; The yield a run takes at its fixed places, from a fiber that can reach the scheduler.
;; docs/stdlib/check/time.md
;; docs/stdlib/check/overview.md

(fn []
  (defn pause []
    "Yield to the scheduler, so that a fiber whose timer is due takes its
     turn. A fiber that withholds :io cannot reach the scheduler, and does
     nothing."
    (when (contains? (fiber/caps) :io) (ev/sleep 0))
    nil)

  {:pause pause})
