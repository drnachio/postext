/*
 * title: Hyphenation patterns for Croatian
 * copyright: Copyright (C) 1994, 1996, 2011, 2015 Igor Marinović
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * language:
 *     name: Croatian
 *     tag: hr
 * authors:
 *   -
 *     name: Igor Marinović
 *     contact: marinowski (at) gmail.com
 * licence:
 *     - This file is available under any of these licences:
 *     -
 *         name: LPPL
 *         version: 1
 *         or_later: true
 *         url: http://www.latex-project.org/lppl/lppl-1-0.html
 *     -
 *         text: >
 *             Permission is hereby granted, free of charge, to any person obtaining
 *             a copy of this file and any associated documentation
 *             (the "Data Files") to deal in the Data Files
 *             without restriction, including without limitation the rights to use,
 *             copy, modify, merge, publish, distribute, and/or sell copies of
 *             the Data Files, and to permit persons to whom the Data Files
 *             are furnished to do so, provided that
 *             (a) this copyright and permission notice appear with all copies
 *             of the Data Files,
 *             (b) this copyright and permission notice appear in associated
 *             documentation, and
 *             (c) there is clear notice in each modified Data File
 *             as well as in the documentation associated with the Data File(s)
 *             that the data has been modified.
 *
 *             THE DATA FILES ARE PROVIDED "AS IS", WITHOUT WARRANTY OF
 *             ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
 *             WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
 *             NONINFRINGEMENT OF THIRD PARTY RIGHTS.
 *             IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS
 *             NOTICE BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL
 *             DAMAGES, OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE,
 *             DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER
 *             TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR
 *             PERFORMANCE OF THE DATA FILES.
 *
 *             Except as contained in this notice, the name of a copyright holder
 *             shall not be used in advertising or otherwise to promote the sale,
 *             use or other dealings in these Data Files without prior
 *             written authorization of the copyright holder.
 * hyphenmins:
 *     typesetting:
 *         left: 2
 *         right: 2
 * changes:
 *     - Late 1994 first version
 *     - Beginning of 1996 much more improved version (date of last change: 19.03.1996).
 *     - In summer 2008 patterns incorporated into hyph-utf8 and renamed from hrhyph.tex to hyph-hr.tex.
 *     - 06.06.2011 LPPL licence added.
 *
 * Converted from hyph-hr.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from 'hypher';

const language: HyphenationLanguage = {
  leftmin: 2,
  rightmin: 2,
  patterns: {
    3: "b1bb1cb1čb1ćb1db1đb1fb1gb1h1bjb1k1blb1mb1nb1p1brb1sb1šb1t1bvb1zb1žc1bc1cc1čc1ćc1dc1đc1fc1gc1h1cjc1k1clc1mc1nc1p1crc1sc1šc1t1cvc1zc1žč1bč1cč1čč1ćč1dč1đč1fč1gč1h1čjč1k1člč1mč1nč1p1črč1sč1šč1t1čvč1zč1žć1bć1cć1čć1ćć1dć1đć1fć1gć1hć1jć1k1ćlć1mć1nć1p1ćrć1sć1šć1t1ćvć1zć1žd1bd1cd1čd1ćd1dd2žd1đd1fd1h1djd1kd1md1nd1p1drd1sd1šd1t1dvd1zđ1bđ1cđ1čđ1ćđ1dđ1đđ1fđ1gđ1h1đjđ1k1đlđ1mđ1nđ1p1đrđ1sđ1šđ1t1đvđ1zđ1žf1bf1cf1čf1ćf1df1đf1ff1gf1h1fjf1k1flf1mf1nf1p1frf1sf1šf1t1fvf1zf1žg1bg1cg1čg1ćg1dg1đg1fg1gg1h1gjg1k1glg1mg1ng1p1grg1sg1šg1t1gvg1zg1žh1bh1ch1čh1ćh1dh1đh1fh1gh1h1hjh1k1hlh1mh1nh1p1hrh1sh1šh1t1hvh1zh1žj1bj1cj1čj1ćj1dj1đj1fj1gj1hj1jj1kj1lj1mj1nj1pj1rj1sj1šj1tj1vj1zj1žk1bk1ck1čk1ćk1dk1đk1fk1gk1h1kjk1kk1lk1mk1nk1p1krk1sk1šk1tk1vk1zk1žl1bl1cl1čl1ćl1dl1đl1fl1gl1hl1kl1ll1ml1nl1pl1rl1sl1šl1tl1vl1zl1žm1bm1cm1čm1ćm1dm1đm1fm1gm1h1mjm1k1mlm1mm1nm1p1mrm1sm1šm1t1mvm1zm1žn1bn1cn1čn1ćn1dn1đn1fn1gn1hn1k1nln1mn1nn1pn1rn1sn1šn1t1nvn1zn1žp1bp1cp1čp1ćp1dp1đp1fp1g1pjp1k1plp1mp1np1p1prp1sp1šp1t1pvp1zp1žr1br1cr1čr1ćr1dr1đr1fr1gr1hr1jr1kr1lr1mr1nr1pr1rr1sr1šr1tr1vr1zr1ž1sbs1c1sč1sć1sd1sđ1sf1sg1sh1sj1sks1l1sms1ns1p1sr1ss1sšs1t1sv1sz1sž1šbš1cš1čš1ć1šd1šđ1šf1šg1šh1šj1škš1l1šmš1n1šp1šr1šs1šš1št1šv1šz1šžt1bt1ct1čt1ćt1dt1đt1ft1gt1h1tjt1k1tlt1mt1nt1p1trt1st1št1t1tvt1zt1žv1bv1cv1čv1ćv1dv1đv1fv1gv1hv1jvj_v1kv1lv1mv1nv1p1vrv1sv1šv1tv1vv1zv1žz1b1zc1zč1zćz1d1zđ1zfz1g1zh1zj1zkz1lz1mz1n1zpz1rz1s1zš1zt1zv1zz1zžž1b1žc1žč1žć1žd1žđ1žf1žg1žhž1j1žk1žl1žmž1n1žp1žr1žs1žš1žt1žv1žz1žž",
    4: "a1a2a1e2a1i2a1o2a1u2e1a2e1e2e1i2e1o2e1u2i1a2i1e2i1i2i1o2i1u2o1a2o1e2o1i2o1o2o1u2u1a2u1e2u1i2u1o2u1u2a1baa1bea1bia1boa1bua1caa1cea1cia1coa1cua1čaa1čea1čia1čoa1čua1ćaa1ćea1ćia1ćoa1ćua1daa1dea1dia1doa1dua1đaa1đea1đia1đoa1đua1faa1fea1fia1foa1fua1gaa1gea1gia1goa1gua1haa1hea1hia1hoa1hua1jaa1jea1jia1joa1jua1kaa1kea1kia1koa1kua1laa1lea1lia1loa1lua1maa1mea1mia1moa1mua1naa1nea1nia1noa1nua1paa1pea1pia1poa1pua1raa1rea1ria1roa1rua1saa1sea1sia1soa1sua1šaa1šea1šia1šoa1šua1taa1tea1tia1toa1tua1vaa1vea1via1voa1vua1zaa1zea1zia1zoa1zua1žaa1žea1žia1žoa1žue1bae1bee1bie1boe1bue1cae1cee1cie1coe1cue1čae1čee1čie1čoe1čue1ćae1ćee1ćie1ćoe1ćue1dae1dee1die1doe1due1đae1đee1đie1đoe1đue1fae1fee1fie1foe1fue1gae1gee1gie1goe1gue1hae1hee1hie1hoe1hue1jae1jee1jie1joe1jue1kae1kee1kie1koe1kue1lae1lee1lie1loe1lue1mae1mee1mie1moe1mue1nae1nee1nie1noe1nue1pae1pee1pie1poe1pue1rae1ree1rie1roe1rue1sae1see1sie1soe1sue1šae1šee1šie1šoe1šue1tae1tee1tie1toe1tue1vae1vee1vie1voe1vue1zae1zee1zie1zoe1zue1žae1žee1žie1žoe1žui1bai1bei1bii1boi1bui1cai1cei1cii1coi1cui1čai1čei1čii1čoi1čui1ćai1ćei1ćii1ćoi1ćui1dai1dei1dii1doi1dui1đai1đei1đii1đoi1đui1fai1fei1fii1foi1fui1gai1gei1gii1goi1gui1hai1hei1hii1hoi1hui1jai1jei1jii1joi1jui1kai1kei1kii1koi1kui1lai1lei1lii1loi1lui1mai1mei1mii1moi1mui1nai1nei1nii1noi1nui1pai1pei1pii1poi1pui1rai1rei1rii1roi1rui1sai1sei1sii1soi1sui1šai1šei1šii1šoi1šui1tai1tei1tii1toi1tui1vai1vei1vii1voi1vui1zai1zei1zii1zoi1zui1žai1žei1žii1žoi1žuo1bao1beo1bio1boo1buo1cao1ceo1cio1coo1cuo1čao1čeo1čio1čoo1čuo1ćao1ćeo1ćio1ćoo1ćuo1dao1deo1dio1doo1duo1đao1đeo1đio1đoo1đuo1fao1feo1fio1foo1fuo1gao1geo1gio1goo1guo1hao1heo1hio1hoo1huo1jao1jeo1jio1joo1juo1kao1keo1kio1koo1kuo1lao1leo1lio1loo1luo1mao1meo1mio1moo1muo1nao1neo1nio1noo1nuo1pao1peo1pio1poo1puo1rao1reo1rio1roo1ruo1sao1seo1sio1soo1suo1šao1šeo1šio1šoo1šuo1tao1teo1tio1too1tuo1vao1veo1vio1voo1vuo1zao1zeo1zio1zoo1zuo1žao1žeo1žio1žoo1žuu1bau1beu1biu1bou1buu1cau1ceu1ciu1cou1cuu1čau1čeu1čiu1čou1čuu1ćau1ćeu1ćiu1ćou1ćuu1dau1deu1diu1dou1duu1đau1đeu1điu1đou1đuu1fau1feu1fiu1fou1fuu1gau1geu1giu1gou1guu1hau1heu1hiu1hou1huu1jau1jeu1jiu1jou1juu1kau1keu1kiu1kou1kuu1lau1leu1liu1lou1luu1mau1meu1miu1mou1muu1nau1neu1niu1nou1nuu1pau1peu1piu1pou1puu1rau1reu1riu1rou1ruu1sau1seu1siu1sou1suu1šau1šeu1šiu1šou1šuu1tau1teu1tiu1tou1tuu1vau1veu1viu1vou1vuu1zau1zeu1ziu1zou1zuu1žau1žeu1žiu1žou1žub1dž2bj_2bl_b1nj2br_2bv_c1dž2cj_2cl_c1nj2cr_2cv_č1dž2čj_2čl_č1nj2čr_2čv_ć1dž2ćl_ć1nj2ćr_2ćv_2d1g2dj_2d1ld1nj2dr_2dv_dž1bdž1cdž1čdž1ćdž1ddž1đdž1fdž1gdž1h1džjdž1k1džldž1mdž1ndž1p1džrdž1sdž1šdž1t1džvdž1zdž1žđ1dž2đj_2đl_đ1nj2đr_2đv_f1dž2fj_2fl_f1nj2fr_2fv_g1dž2gj_2gl_g1nj2gr_2gv_h1dž2hj_2hl_h1nj2hr_2hv_j1džj1njk1dž2kj_k1nj2kr_l1džl1njlj1blj1clj1člj1ćlj1dlj1đlj1flj1glj1hlj1k1ljllj1mlj1nlj1p1ljrlj1slj1šlj1t1ljvlj1zlj1žm1dž2mj_2ml_m1nj2mr_2mv_n1dž2nj_2nl_n1nj2nv_nj1bnj1cnj1čnj1ćnj1dnj1đnj1fnj1gnj1h1njjnj1k1njlnj1mnj1nnj1p1njrnj1snj1šnj1t1njvnj1znj1žp1dž2p1h2pj_2pl_p1nj2pr_2pv_r1džr1nj2sb_2sč_2sć_2sd_1sdž2sđ_2sf_2sg_2sh_2sj_2sk_1slj2sm_2sn_1snj2sr_2ss_2sš_2st_2sv_2sz_2sž_2šb_2šd_1šdž2šđ_2šf_2šg_2šh_2šj_2šk_2šm_2šp_2šr_2šs_2šš_2št_2šv_2šz_2šž_t1dž2tj_2tl_t1nj2tr_2tv_v1džv1nj2zc_2zč_2zć_1zdž2zđ_2zf_2zh_2zj_2zk_1znj2zp_2zš_2zt_2zv_2zz_2zž_2žb_2žc_2žč_2žć_2žd_1ždž2žđ_2žf_2žg_2žh_2žk_2žl_ž1lj2žm_2žn_2žp_2žr_2žs_2žš_2žt_2žv_2žz_2žž__zg22rt__iz1_is1",
    5: "a1džaa1džea1džia1džoa1džua1ljaa1ljea1ljia1ljoa1ljua1njaa1njea1njia1njoa1njue1džae1džee1džie1džoe1džue1ljae1ljee1ljie1ljoe1ljue1njae1njee1njie1njoe1njui1džai1džei1džii1džoi1džui1ljai1ljei1ljii1ljoi1ljui1njai1njei1njii1njoi1njuo1džao1džeo1džio1džoo1džuo1ljao1ljeo1ljio1ljoo1ljuo1njao1njeo1njio1njoo1njuu1džau1džeu1džiu1džou1džuu1ljau1ljeu1ljiu1ljou1ljuu1njau1njeu1njiu1njou1nju2b1lj2c1lj2č1lj2ć1lj2d1ljdž1dž2džj_2džl_dž1nj2džr_2džv_2đ1lj2f1lj2g1lj2h1lj2j1lj1k2lj2klj_2l1ljlj1dž2ljl_lj1ljlj1nj2ljr_2ljv_2m1lj2n1ljnj1dž2njj_2njl_nj1nj2njr_2njv_2p1lj2r1lj2sdž_2slj_2snj_2šdž_2š1lj2š1nj2t1lj1v2je2v1lj2zdž_2z1lj2znj_2ždž_2ž1nj2d1vj2d1vrć1s2td1s2mj1z2gr2n1tr2z1nm2p1t2d1vlr2t1cr2n1cr2č1k2s1hrz1v2l2z1vrr2k1nr2c1ns2p1nj1s2lr2d1n2š1tvr2t1sn2t1s2s1krr2n1kd1š2kd1s2pr2t1m1r2jek2s1pt1s2tl2m1sr2h1kj1s2ts1v2lr2p1ct1k2ls1k2ln2t1n2d1jaz1r2jd1s2tn2k1cr2t1kr2g1nr2h1tr2t1nr2v1nr1s2tn2s1tl2f1t",
    6: "2dž1lj2nj1ljz1g2njr2h1njr2dž1b_na2j1_be2z1_ne2o3",
  },
};

export default language;
