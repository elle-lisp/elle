(elle/epoch 22)
; audited: 2026-12-02
; The clean units of leek's tests that read a struct by its keys: leek gives each of them no verdict.
; src/leek/plant.md
; tests/lang/overview.md

(fn []
  (def {:array-of array-of
        :call-of call-of
        :const-of const-of
        :function function
        :key-of key-of
        :kind-of kind-of
        :make-block make-block
        :move-of move-of
        :native-of native-of
        :release release
        :rest-of rest-of
        :ret ret
        :returning returning} ((import "./helpers")))
  (def {:raising raising} ((import "./fibers")))

  (defn gets [kind key]
    "A function that makes the struct s of :k and x, reads KEY of s with an
   instruction of KIND, and returns whether it read x. s owns x, and the
   release of s frees both."
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  x, region 0
                            (const-of 1 :k)  ; 1
                            (native-of 2 "struct")  ; 2
                            (call-of 3 2 [1 0])  ; 3  s, region 1, holds :k and x
                            (move-of 0 :into 3)  ; 4  s owns x
                            (const-of 0 nil)  ; 5  the register lets go of x
                            (key-of kind 4 3 key)  ; 6  y is x, or nil
                            (kind-of :is-array-mut 5 4)  ; 7  reads y
                            (release 3)]  ; 8  frees s and x
                           (ret 5))]))  ; 9

  ; The struct holds :h, then :k, then :k, then 7, so the value of :h is the
  ; first item that equals :k.
  (def by-key
    (function [(make-block 0
                           [(const-of 0 :h)  ; 0
                            (const-of 1 :k)  ; 1
                            (const-of 2 7)  ; 2
                            (native-of 3 "struct")  ; 3
                            (call-of 4 3 [0 1 1 2])  ; 4  s, region 0
                            (key-of :struct-get-or-nil 5 4 :k)  ; 5
                            (release 4)]  ; 6
                           (ret 5))]))  ; 7

  ; r keeps the pointer to x and owns nothing, so the release of r leaves x.
  (def rests
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  x, region 0
                            (const-of 1 :k)  ; 1
                            (const-of 2 :j)  ; 2
                            (const-of 3 7)  ; 3
                            (native-of 4 "struct")  ; 4
                            (call-of 5 4 [1 0 2 3])  ; 5  s, region 1
                            (move-of 0 :into 5)  ; 6  s owns x
                            (const-of 0 nil)  ; 7  the register lets go of x
                            (rest-of 6 5 [:j])  ; 8  r, region 2, holds :k and x
                            (key-of :struct-get-or-nil 7 6 :k)  ; 9  y is x
                            (release 6)  ; 10  frees r alone
                            (kind-of :is-array-mut 8 7)  ; 11  reads y
                            (release 5)]  ; 12  frees s and x
                           (ret 8))]))  ; 13

  (defn rest-holds [key]
    "A function that makes the struct s of :k nil and :j 8, and returns whether
   the rest of s without :j holds KEY."
    (function [(make-block 0
                           [(const-of 0 :k)  ; 0
                            (const-of 1 nil)  ; 1
                            (const-of 2 :j)  ; 2
                            (const-of 3 8)  ; 3
                            (native-of 4 "struct")  ; 4
                            (call-of 5 4 [0 1 2 3])  ; 5  s, region 0
                            (rest-of 6 5 [:j])  ; 6  r, region 1
                            (key-of :struct-has-key 7 6 key)  ; 7
                            (release 6)  ; 8
                            (release 5)]  ; 9
                           (ret 7))]))  ; 10

  ; The rest of 7, which is no struct, is a struct of no key.
  (def rests-nothing
    (function [(make-block 0
                           [(const-of 0 7)  ; 0
                            (rest-of 1 0 [])  ; 1  r, region 0
                            (kind-of :type-of 2 1)  ; 2
                            (release 1)]  ; 3
                           (ret 2))]))  ; 4

  (defn on-array [instrs r]
    "A function that makes the empty array x into the register 0, runs INSTRS,
   frees x, and returns the register R."
    (function [(make-block 0 (concat [(array-of 0 [])] instrs [(release 0)])
                           (ret r))]))

  (defn on-seven [instrs r]
    "A unit that writes 7 into the register 0, runs INSTRS, and returns the
   register R."
    (returning (concat [(const-of 0 7)] instrs) r))

  ; The child of `raising` raises, and its error value, region 3, is a leaf in
  ; the register 5: {:error :leek :kind :pop} from `pops-empty`, and the host's
  ; {:error :type-error :message "..."} from `pushes-frozen`.

  (defn error-key [kind key &named over]
    "A unit that reads KEY of the error value of the body OVER, or of
   `pops-empty`, with an instruction of KIND, and returns what it read."
    (raising [(key-of kind 6 5 key)] 6 :over over))

  (defn error-rest [excluded key &named over]
    "A unit that makes the rest of the error value of the body OVER, or of
   `pops-empty`, without EXCLUDED, and returns the value of KEY in it."
    (raising [(rest-of 6 5 excluded)  ; 7  r, region 4
              (key-of :struct-get-or-nil 7 6 key)  ; 8
              (release 6)] 7 :over over))  ; 9
  {:by-key by-key
   :error-key error-key
   :error-rest error-rest
   :gets gets
   :on-array on-array
   :on-seven on-seven
   :rest-holds rest-holds
   :rests rests
   :rests-nothing rests-nothing})
