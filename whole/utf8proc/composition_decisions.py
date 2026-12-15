"""Relate the guarded pair-selection blocks checked by prove_composition_tables."""
import z3 as z


def prove_decisions():
    current, starter = z.BitVecs("current starter",32)
    cls, maximum, row, second = z.BitVecs("class maximum starter_row current_row",16)
    live, divisible, found = z.Bools("have_starter syllable_multiple_of_28 found_in_sorted_row")
    mapped = z.BitVec("combined_from_same_row",32)
    x = starter - 0xac00
    lead, vowel, trail = starter-0x1100, current-0x1161, current-0x11a8
    c_valid = z.ULE(current,0x10ffff)
    r_valid = z.ULT(z.ZeroExt(32,current),0x110000)
    c_eligible = z.And(c_valid,live,cls>maximum)
    r_eligible = z.And(r_valid,live,z.Not(cls<=maximum))
    # C tests the leading Jamo first and only tries LV+T on its other
    # branch. Rust tests the vowel first, then tries LV+T on either miss.
    c_lv = z.And(z.ULE(lead,18),z.ULE(vowel,20))
    r_lv = z.And(z.ULE(vowel,20),z.ULT(lead,19))
    # The caller exhaustively checks both emitted divisibility tests at
    # every x in [0,11172). Outside this range neither result is used.
    c_lvt = z.And(z.UGT(lead,18),z.ULE(x,11171),divisible,z.ULE(trail,26))
    r_lvt = z.And(z.Not(r_lv),z.ULT(x,11172),z.ULE(trail,26),divisible)
    c_table = z.And((row & 1023)!=1023,z.Extract(15,8,second)<0,found)
    r_table = z.And(z.ZeroExt(48,row & 1023)!=1023, second<0,found)
    # 'found' and 'mapped' denote the same immutable slot: the parent
    # checker verifies both scan orders for every key and gap in every row.
    def action(valid, eligible, lv, lvt, table):
        return z.If(z.Not(valid),0,z.If(z.And(eligible,z.Or(lv,lvt,table)),1,
                                       z.If(cls==0,2,3)))

    c_action = action(c_valid,c_eligible,c_lv,c_lvt,c_table)
    r_action = action(r_valid,r_eligible,r_lv,r_lvt,r_table)
    c_idx = lead + (lead+lead*4)*4 + vowel
    r_idx = lead + (lead+lead*4)*4 + vowel
    c_value = z.If(c_lv,0xac00+c_idx*28,z.If(c_lvt,starter+current-0x11a7,mapped))
    r_value = z.If(r_lv,0xac00+r_idx+3*(r_idx+8*r_idx),z.If(r_lvt,starter+current+0xffffee59,mapped))
    results = []
    def prove(name,guard,claim):
        solver = z.Solver()
        solver.add(guard)
        assert solver.check()==z.sat, name
        solver.add(z.Not(claim))
        assert solver.check()==z.unsat, name
        results.append(name)

    prove("valid word and attempt guard",True,z.And(c_valid==r_valid,c_eligible==r_eligible))
    prove("same Hangul pair or table fallback",c_eligible,z.And(c_lv==r_lv,c_lvt==r_lvt))
    prove("same ordinary table gate",z.And(c_eligible,z.Not(c_lv),z.Not(c_lvt)),c_table==r_table)
    prove("same output action",True,c_action==r_action)
    prove("same replacement word",c_action==1,c_value==r_value)
    prove("Hangul output stays a valid scalar",z.And(c_action==1,z.Or(c_lv,c_lvt),
          z.Implies(c_lvt,z.ULE(x,11144))),
          z.And(z.UGE(c_value,0xac00),z.ULE(c_value,0xd7a3)))
    return results
