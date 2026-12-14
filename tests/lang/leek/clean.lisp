(elle/epoch 22)
; audited: 2026-12-14
; Each clean unit of leek's tests by name, with its arguments: the units the law of planting reads.
; src/leek/plant.md
; tests/lang/overview.md
;
; A test that adds a clean unit defines it in one of the modules below, and
; names it here. A unit that draws a verdict stays in its own test file.

(fn []
  (def {:key-of key-of
        :kind-of kind-of
        :length-of length-of
        :part-of part-of
        :ref-of ref-of} ((import "./helpers")))
  ; Every unit module's answer, as one struct from each unit's name to it.
  (def u
    (fold merge {}
          [((import "./ascall")) ((import "./calls")) ((import "./cells"))
           ((import "./consts")) ((import "./declared")) ((import "./deep"))
           ((import "./entries")) ((import "./fibers")) ((import "./natives"))
           ((import "./outside")) ((import "./plain")) ((import "./reads"))
           ((import "./shapes")) ((import "./structs")) ((import "./units"))]))

  (def clean-units
    [["pair-reader :first" [(u:pair-reader :first)] []]
     ["pair-reader :rest" [(u:pair-reader :rest)] []]
     ["chooses 7" [u:chooses] [7]] ["chooses false" [u:chooses] [false]]
     ["frees-nothing" [u:frees-nothing] []] ["owner-twin" [u:owner-twin] []]
     ["popped" [u:popped] []] ["immediates" [u:immediates] []]
     ["stored-twin" [u:stored-twin] []] ["frozen-twin" [u:frozen-twin] []]
     ["itself" [u:itself] []] ["equals" [u:equals] []]
     ["inserted" [u:inserted] []] ["grown" [u:grown] []] ["self" [u:self] []]
     ["owned-twin" [u:owned-twin] []] ["through-twin" [u:through-twin] []]
     ["dropped-twin" [u:dropped-twin] []] ["returned" [u:returned] []]
     ["again-twin" [u:again-twin] []] ["picks" [u:picks] [7 8]]
     ["three-steps" [u:three-steps] []]
     ["caller :first" [(u:caller :first) u:pairs-up] []]
     ["caller :rest" [(u:caller :rest) u:pairs-up] []]
     ["borrows" [u:borrows u:measures] []]
     ["moved-in" [u:moved-in u:measures] []]
     ["frees-self-twin" [u:runs-k u:frees-self-twin] []]
     ["drops-twin" [u:holds u:drops-twin] []] ["tails" [u:tails u:ends] []]
     ["native-tail" [u:native-tail] []] ["walks" [u:walks u:heads] []]
     ["loads" [u:loads] []] ["stores" [u:stores] []]
     ["cell-borrows" [u:cell-borrows] []]
     ["cell-owns-twin" [u:cell-owns-twin] []] ["swapped" [u:swapped] []]
     ["shares" [u:shares u:sets] []]
     ["src-reader :array-mut-len" [(u:src-reader :array-mut-len)] []]
     ["src-reader :type-of" [(u:src-reader :type-of)] []]
     ["src-reader :is-array-mut" [(u:src-reader :is-array-mut)] []]
     ["same" [u:same] []] ["twins" [u:twins] []] ["bounded" [u:bounded] []]
     ["template-reader string"
      [(u:template-reader u:held-text (kind-of :type-of 1 0))] []]
     ["template-reader pair"
      [(u:template-reader (quote (1)) (part-of :first 1 0))] []]
     ["template-reader array" [(u:template-reader [1 2] (length-of 1 0))] []]
     ["leaf-equals" [u:leaf-equals] []] ["leaf-paired" [u:leaf-paired] []]
     ["first-or-nil"
      [(u:template-reader (pair 1 2) (kind-of :first-or-nil 1 0))] []]
     ["rest-or-nil" [(u:template-reader (pair 1 2) (kind-of :rest-or-nil 1 0))]
      []]
     ["first-destructure"
      [(u:template-reader (pair 1 2) (kind-of :first-destructure 1 0))] []]
     ["rest-destructure"
      [(u:template-reader (pair 1 2) (kind-of :rest-destructure 1 0))] []]
     ["array-mut-ref-or-nil"
      [(u:template-reader [1 2] (ref-of :array-mut-ref-or-nil 1 0 1))] []]
     ["array-mut-ref-destructure"
      [(u:template-reader [1 2] (ref-of :array-mut-ref-destructure 1 0 1))] []]
     ["text-holds" [(u:text-holds "c, a leaf")] []]
     ["or-nil-twin" [u:or-nil-twin] []] ["freeze-twin" [u:freeze-twin] []]
     ["pushes" [u:pushes] []] ["suspends" [u:suspends u:gives] []]
     ["suspends-native" [u:suspends-native] []] ["sliced" [u:sliced] []]
     ["slice-twin" [u:slice-twin] []]
     ["constant-reader string"
      [(u:constant-reader u:text (kind-of :type-of 1 0))] []]
     ["constant-pair one" [(u:constant-pair u:text u:text)] []]
     ["constant-pair two" [(u:constant-pair u:text u:twin)] []]
     ["calls-constant" [u:calls-constant u:loads-text] []]
     ["borrows-constant" [u:borrows-constant] []] ["cyclic" [u:cyclic] []]
     ["two-paths" [u:two-paths] []]
     ["text-compare :eq" [(u:text-compare :eq u:compared-text)] []]
     ["text-compare :lt" [(u:text-compare :lt "abd, a leaf of text")] []]
     ["equal-inside" [u:equal-inside] []] ["paired" [u:paired] []]
     ["head-twin" [u:head-twin] []] ["appended" [u:appended] []]
     ["listed" [u:listed] []] ["staged 1" (u:staged 1 nil) []]
     ["staged 2" (u:staged 2 nil) []]
     ["staged value" (u:staged 1 "fiber/value") []]
     ["first-param" u:first-param []] ["handed" u:handed []] ["tidy" u:tidy []]
     ["abandoned-twin" u:abandoned-twin []] ["parked" u:parked []]
     ["taken" u:taken []] ["released-inside" u:released-inside []]
     ["typed" (u:typed :type-of) []] ["recovers" u:recovers []]
     ["keyed :k" [(u:keyed :k)] []] ["keyed :j" [(u:keyed :j)] []]
     ["boxed" [u:boxed] []]
     ["gets or-nil :k" [(u:gets :struct-get-or-nil :k)] []]
     ["gets or-nil :j" [(u:gets :struct-get-or-nil :j)] []]
     ["gets destructure :k" [(u:gets :struct-get-destructure :k)] []]
     ["by-key" [u:by-key] []] ["rests" [u:rests] []]
     ["rest-holds :k" [(u:rest-holds :k)] []]
     ["rest-holds :j" [(u:rest-holds :j)] []]
     ["rests-nothing" [u:rests-nothing] []]
     ["on-array or-nil"
      [(u:on-array [(key-of :struct-get-or-nil 1 0 :k) (kind-of :is-nil 2 1)] 2)]
      []]
     ["on-array has-key" [(u:on-array [(key-of :struct-has-key 1 0 :k)] 1)] []]
     ["on-seven or-nil"
      (u:on-seven [(key-of :struct-get-or-nil 1 0 :k) (kind-of :is-nil 2 1)] 2)
      []]
     ["on-seven has-key" (u:on-seven [(key-of :struct-has-key 1 0 :k)] 1) []]
     ["error-key :kind" (u:error-key :struct-get-or-nil :kind) []]
     ["error-key :error" (u:error-key :struct-has-key :error) []]
     ["error-key host"
      (u:error-key :struct-get-or-nil :error :over u:pushes-frozen) []]
     ["error-key :message"
      (u:error-key :struct-has-key :message :over u:pushes-frozen) []]
     ["error-rest :kind" (u:error-rest [:error] :kind) []]
     ["error-rest host" (u:error-rest [:message] :error :over u:pushes-frozen)
      []] ["keyed :k @struct" [(u:keyed :k "@struct")] []]
     ["keyed :j @struct" [(u:keyed :j "@struct")] []]
     ["read-by or-nil" [(u:read-by :struct-get-or-nil)] []]
     ["read-by destructure" [(u:read-by :struct-get-destructure)] []]
     ["read-by has-key" [(u:read-by :struct-has-key)] []]
     ["rested :j" [(u:rested (fn [r] (key-of :struct-get-or-nil 7 r :j)))] []]
     ["rested type" [(u:rested (fn [r] (kind-of :type-of 7 r)))] []]
     ["set-made" [(u:set-made :type-of)] []] ["set-holds" [u:set-holds] []]
     ["stringed" [u:stringed] []] ["string-borrows" [u:string-borrows] []]
     ["byted" [u:byted] []]])
  {:clean-units clean-units})
