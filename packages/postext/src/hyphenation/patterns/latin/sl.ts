/*
 * title: Hyphenation patterns for Slovenian
 * copyright: Copyright (C) 1990 Matjaž Vrečko
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * language:
 *     name: Slovenian
 *     tag: sl
 * version: 2.3
 * authors:
 *   -
 *     name: Matjaž Vrečko
 *     affiliation: TeXCeX
 *     contact: matjaz (at) mg-soft.si
 * licence:
 *     - This file is available under any of these licences:
 *     -
 *         name: LPPL
 *         version: 1
 *         or_later: true
 *         url: http://www.latex-project.org/lppl/lppl-1-0.html
 *     -
 *         name: MIT
 *         url: https://opensource.org/licences/MIT
 *         text: >
 *             Permission is hereby granted, free of charge, to any person
 *             obtaining a copy of this software and associated documentation
 *             files (the "Software"), to deal in the Software without
 *             restriction, including without limitation the rights to use,
 *             copy, modify, merge, publish, distribute, sublicense, and/or sell
 *             copies of the Software, and to permit persons to whom the
 *             Software is furnished to do so, subject to the following
 *             conditions:
 *
 *             The above copyright notice and this permission notice shall be
 *             included in all copies or substantial portions of the Software.
 *
 *             THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
 *             EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES
 *             OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
 *             NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
 *             HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
 *             WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
 *             FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
 *             OTHER DEALINGS IN THE SOFTWARE.
 * hyphenmins:
 *     typesetting:
 *         left: 2
 *         right: 2
 * changes:
 *     - 1990       First version of `hyphen.si' (Matjaž Vrečko, TeXCeX)
 *
 *     - >
 *         Some cosmetic changes done later on, but none of these apply any more;
 *         the patterns are still the same as they were originally:
 *     - 1994-05-17 Use of code page 852 in patterns (Leon Žlajpah)
 *     - 1995-04-06 Release of `sihyph21.tex'
 *     - 1995-06-20 >
 *             Added \slovenehyphenmins
 *             Release of `sihyph22.tex'
 *     - 1997-15-04 >
 *             Some changes concerning "c, "s, "z and ...
 *             Release of `sihyph23.tex'
 *     - 2007-01-20 >
 *             `sihyph23.tex' renamed to `slhyph.tex'
 *             (sl is the proper language code for Slovenian)
 *
 * Converted from hyph-sl.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from 'hypher';

const language: HyphenationLanguage = {
  leftmin: 2,
  rightmin: 2,
  patterns: {
    3: "a1aa1ba1ca1ča1da1fa1ga1ha1ia1ja1ka1la1ma1na1oa1pa1sa1ša1ta1va1žbe1b1hbi1b1mbo1b1zb1ž2cc2ckči11čj1čld2ed2oe1ae1be1ce1če1de1ee1fe1ge1he1ie1je1ke1le1me1ne1pe1se1še1te1v2ewe1ze1ž1fafe12ftfu1go1gu11hui1ai1bi1ci1di1fi1gi1hi1ii1ji1ki1li1mi1ni1pi1ri1si1ši1ti1ui1vi1xi1zi1ž2jhju1ki11knko1le1lo1na12nčne1nu1o1ao1bo1co1čo1do1eo1fo1go1ho1io1jo1ko1lo1mo1no1oo1po1so1šo1to1uo1vo1yo1zo1žpe1po1qu2re1r1fri1ro1r1rr1ž1scsi11spsu1š2čt1ftu1u1bu1cu1ču1du1eu1fu1gu1hu1iu1ju1lu1mu1nu1pu1su1šu1tu1vu1zu1ž2včv1fv1gvz21wawo2x1f1yey1jy1ly1wz1cz1g1zi1zn1zoz1šz1t1zuz1ž_č8_š8_ž88ž_8š_8č_",
    4: "_is1_iz1_od1_st4ad2la1e1af1ta4hma4jfak4sa4mza4nma4pha1raa1rea1ria1roa1rua4sša4tfat4ia1u1a4ufa2uka4ula4vža1zeba4u2b1c2b1č2b1dbe4vb1ja2b1k4bmi2b1n2b1s2b1š2b1t2b1v2ch_c1kack1s2c1n2c1t2č1b2č1g2č1k2č1n4čop2č1p2č1s4čup2d1b2d1c2d1č2d1d2d1g2d1hdis12d1j2d1kd2lid1lo2d3m2d1p2d1s2d1š2d1td4ur2d1veb4je4čde4čte4dfed2le4epe4ffei2ze1o1e1rae1ree4rfe1rie1roe4rre1rue4šp4ethe1u1e4wte4ywez2gez4le4zte4zž2f1n2f1s2g1d2g1tha4u2h1čhe4i2h1k4hl_h4lo2h1n2h1š2h1ti4csi1čai1čei1čii1čui1e14ighi4kč4ile4iloi4mh1ind2ine1inp1inši1o14ireis4a2issiz1li2zriz1u2j1b2j1c2j1č2j1d2j1gj1hi2j1k2j1l2j1m2j1n4job2jos4jož2j1p2j1rjra12j1s2j1š2j1t2juč2jus2j1v2j1z2k1c2k1d2k1mkok41kre2ks_ks1cks1pks1t2k1t3ktr2l1b2l1c2l1č2l1dle4e2l1f2l1g2l1hl2i11liz2lj_4ljc2ljč2ljk2ljn2ljs2ljš2l1k2l1l2l1m2l1n1loč2l1p2l1s2l1š2l1t2l1v2l1z2l1ž2m1b2m1c2m1č2m1d2m1f2m1k2m1m2m1p2m1s2m1š2m1t2m1v2m1ž1naj1nas1naz2n1b2n1cn1čan1čen1čin1čun4dm1neh2n1f2n1gn4ghn4gv2n1h2nj_2njc2njk2njs2njš4njv2n1k2n1l2n1n2n1p2n1s2n1š2n1tn4tgn4tv2n1v2n1znz4i2n1žo4aso4bzo4cr4ogloiz2o4kbo4kto4lro2olo4omo4pm4opyo1rao1reo1rio1roo1ruoz4boz4goz2noz2ooz2roz2v2p1c1peč4phs2p1k2p1s2p1š2p1t2rae2r1b2r1c2r1č2r1d2r1g2r1hr4in2r1j2r1k2r1l2r1m2r1n2r1p2r1s2r1š2r1tr4th2r1v2r1zrz2l2s1b4sc_s2ci2s1fs4idsis12s1j2sk_s2kns4on2s1s2st_3ste4stf2stk2stm1str2šč_2ščk2ščnše2s2š1jtaz42t1b2t1c2t1d2t1k2t1m2t1s2t1t4tz_2u1aub4ju4bpu1kau1keu1kou1rau1re4urgu1ri1uspu4th2v1b2v1cv1čav1čev1či2v1dve4i1viv2v1j4vjo2v1k2v1m2v1n2v1p4všk2v1tvt4kv2za2vzov3zpv2zu2y1f1z2a2z1b2z1čz3dv2z1hz1ig2z1j2z1kz3kuz1li1zljz1lu2z1mz1obz1ogz2olz4om2z1p1z1r4zri4zru2z1sz4ujz1v2z3vn2ž1b2ž1c2ž1č2ž1j2ž1k4žmi",
    5: "_av5r_ek3s_ek5v_si4sab5baac5ciad5uraf5gaah5miah5moai2n1aj5fiaj5foaj5haaj5heaj5imaj3osa5ju_aj3učaj3ugaj5žna4kstan5mian5ziao2b1ar5xaar5xoar5xuas5ščav5šiav5žaay5toaz5foa4zigaz3laaz3lea4zoba4zraaz5vpaž5mib4ja_b5jelb3jemb5jetb3lepb5lilb5litb5livb5ordbo5vpb3rabb5rasb3rašb3rezb3robbu5kibu5kubu5kvbu5rych5mack1o2c5ko_ckov3ck5weč5mesde4mndi5ck4dind5dletd5litd5liv4dnasd5niv4dobčdo5rddo5včd5razd3repd4revdu5rodu5um4d3vi2d1z2eč5deeč5dieč5doeč3leeč5opeč5tieč5toeč5treč5upe2č1ved5iged5obed5včed5zbef5feef5taeiz5eeob4jeob4reo4dles5dae5staeš5poev5haew5leew5toez5djez5gle5zije5zisez5izez4moe4zobez4reff5mafre4uft5vego5vzh5renič5raič5vr4idorii2n1ik5čaim5hi3inse4inšk3intrisis4i4skvit5priv5joiz4laiz5meiz5moiz5poj5akt4jime2j1odjod4ljraz4ju5dmju2ž1ke5tiko5kdk5satks4po4kst_ks5te4ktraku5rok5vipla4irle5melg5čalu5kilu5kume4dr4mind4minp4minšm5nivm5urnmy5hinad5rnaj3o2n3d2nd5gand5hine3d2ne3zmnez4vng5hang5vino5rdn4ostnsis4nt5gant5gent5viny5quob5glob5jo5obla5obrooc5keoc5kiod5dvod5zdo2d1žoele4ok5baok5beol5reood4lop5me5osebou5kiou5kuov5ško2v1zo5vzaov3zdozd5joz5loož5mi2p3č2pč5kape4ktpet3lph5sopi5zo4plozprez43račurav5z3razl3realre5čv5redčre5jore5kmriz4griz4lriz4n3rodiro5zort5haru5klr3v2jrv5jory5anrž5dase5mase5vp4skres4lavsoni5s4tens4tič5stims4tirsu4bosve5tta5witch5o5temate5xa4tind4tinp4tnajtrt5uub5pouše3suth5oux5emv4červe4člve4čmvi5dvvo5rd3v2pav4pijv4pilv5sknv5šek3v2zg2v3zkza5ukza3vpza1z2za5zd3zbir2z1d2zd5juz4gniz5got2z1isz5las3zlil5zlit5zlivzliz53zlogz5lom3zlož2z1od4zreš4zrez4zrež2z1up2z1uzz4venz4vok2z1z2",
    6: "_obi4d_ob5it_voz5l_voz5n_zliz6ab6roda6doblad6rl_ad6rlaad6roba4j5ekaj6imoaj6stban6dgaan6dhiar6dwaaz4lilaz4litaz4liva4z3očaz5oraaz5oroaz4redba6bbaban3č4b5letabo6chmbre4zgbre4zibre4zrb5režebr6žda4č3letdd6vojde4minde4z3id4i5nodi4skrdi6spr4d3nac4d5nač4d5nap4d3nar4d5neb4d5niz4d3nož4d5obd2d3o2fdo5v4zdre6pndteks6eb6lizeč6vrsed6obeed6obre4dobse4d3očei6pziek6malek6treeo4z5nep5nike5sti_e5stihe5stile4tinšev6preev6steev5stvew6inde3z4drez6ijoez5imnez6istez6lomez6mane4z5orfe6ljtfi6zljfo6urige6igegel5č4ge6njčgi6tprhu6ffmil5č4kis6ertizli4ziz6odeiz6ureje4ks44j5intjsis6tjz6vesko6všekoz6loks6tazla6vz_le6ipzli6dž_4l5izdme4d5nme6dosmi6th_mo6št_mo6vš_5načelna6drana4drena6durna6jakna6jočna4j3una4v3znavze6naz6ornteks4ob5ideod5nalo6drepol6gčaor4dečose4m5ov5semoz6ložoz5nicoz5nišpe4tlepe4v5spev5t4po6dfapo4d3lpo4dnapo6lobpo6stdpz6ig_ra6jžnra6vzare6chtre6digre6ibare6sdarev6skre6zusre6zveri5n4orob6idsek5sisi6gn_sonič4s4plodspod4ls4tra_tek6st4tinos4tinse4t3intto6vž_tr6turud6mi_up6čkave4tinvid6vavi6žg_voz5lez6ane_4z5išč4zredč3z4voj",
    7: "_di6spo_po4d5n_po4v5s_se4k5s6d5elem4d5njačera6z5lera5z4rera5z4veve6t5l3i4n3oslju5d6jna4d5njna4j5ennje4v5so6l5avtpo4d5očra4z5idra4z5orre6dnjure6značse4k5sa6tletnovetle6t",
    8: "_pre6d7ne4z5u4m5",
  },
};

export default language;
