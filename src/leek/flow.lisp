(elle/epoch 19)
# audited: 2026-11-29
# Leek's rule of each terminator: a Jump and a Branch hand their arguments to a block, and a Return answers an effect.
# src/leek/overview.md

(fn []
  (def {:hand hand} ((import "./frames")))

  (defn jump [s]
    "Hand the step S's :args to its :target."
    (hand s:frame (get s:node :target) (get s:node :args [])))

  (defn branch [s]
    "Hand the arguments of the arm the step S's :cond chooses to that arm's block."
    (if (s:use :cond)
      (hand s:frame (get s:node :then-label) (get s:node :then-args []))
      (hand s:frame (get s:node :else-label) (get s:node :else-args []))))

  {:jump jump
   :branch branch
   :return (fn [s] {:effect :return :value (s:use :value)})})
