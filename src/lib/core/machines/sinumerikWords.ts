// The words of the Sinumerik language that take a value and that neither the profile nor its code
// database lists: no extra axis of a machine may have such a name (roadmap 5f-17). As an axis,
// `AP=45` (a polar angle) or `POS[Q1]=20` would be read as a move of an axis called `AP` or `POS`.
//
// Only words of 2 to 8 letters, as an axis name is (`OSP1` and `DIAMCHANA` cannot be one), and only
// words written with a value (`RP=30`, `TURN=2`, `FZ0.03`). A word that never has one (`SUPA`,
// `CFTCP`) or only parentheses (`AC(…)`) keeps its reading beside an axis of the same name.
//
// Source: Siemens SINUMERIK 840D sl/828D, NC Programming, Programming Manual (SW 4.94, 2020), at the
// pages named below. The fixed words the control refuses as well: alarm 4011 of the SINUMERIK 840D sl
// diagnostics manual says that an axis identifier must not be a keyword of the NC language. The
// builder can rename the addresses of p. 1283 to 1288, and sets `XH`, `YH`, `ZH` himself (p. 681 and
// 682). gEdit cannot see that, so it keeps to the names of the manual.

const WORDS: readonly string[] = [
  // Fixed addresses without an axis, p. 1279 and 1280.
  'FLIM OVR OVRRAP PACCLIM SCC SPOS SPOSA',
  // Fixed addresses with an axis in brackets, p. 1280 to 1283.
  'ACC ACCLIMA AX FA FDA FGREF FL FMA FOC FOCOF FOCON FXS FXST FXSW IP JERKLIM JERKLIMA MEAC MEASA MEAWA MOV',
  'OS OSB OSCILL OSCTRL OSE OSNSC OVRA PO POLF POS POSA POSP SRA STA VELOLIM VELOLIMA',
  // Addresses whose name the machine builder can change, p. 1283 to 1288.
  'ADIS ADISPOS ALF ANG AP AR CHF CHR COARSEA CR CUTMOD CUTMODK DIAMCHAN DIAMOFA DIAMONA DILF DISC DISCL',
  'DISPR DISR DITE DITS DL FAD FB FD FINEA FP FRC FRCM GP IPOENDA ISD LEAD LIMS MEAS MEAW OFFN ORIS PL PW',
  'RND RNDM RP RPL SD SF SPN SPP SR ST STAT TCARR THETA TILT TOFF TOFFL TOFFLR TOFFR TU TURN',
  // Further words with a value in the table of all operations, p. 1241 to 1275.
  'ATOL CTOL DISRP FZ ID IDS IR JR KR MOVT OTOL PHI PRIO PSI SCPARA STOLF SVC',
  // An exponent, `1.5EX3`, p. 1255.
  'EX',
  // The opening angle of a taper, p. 679 to 681.
  'NUT',
  // The second contact point of the tool, p. 681 and 682.
  'XH YH ZH',
  // The generic coupling, p. 1246 to 1248.
  'CPBC CPDEF CPDEL CPFMOF CPFMON CPFMSON CPFPOS CPFRS CPLA CPLCTID CPLDEF CPLDEL CPLDEN CPLINSC CPLINTR CPLNUM',
  'CPLOF CPLON CPLOUTSC CPLOUTTR CPLPOS CPMALARM CPMBRAKE CPMPRT CPMRESET CPMSTART CPMVDI CPOF CPON CPRES',
  'CPSYNCOP CPSYNCOV CPSYNFIP CPSYNFIV',
];

export const SINUMERIK_VALUE_WORDS: ReadonlySet<string> = new Set(WORDS.flatMap((row) => row.split(' ')));
