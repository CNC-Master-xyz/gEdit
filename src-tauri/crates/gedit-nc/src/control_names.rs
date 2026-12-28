//! The names a Sinumerik keeps for itself and the code data has no entry for: a name that stands
//! alone in a block (`WALIMON`, `GET(X)`, `CYCLE899(...)`) is one of them, or a program.
//!
//! The lists follow the table of operations of the programming manual (840D sl NC programming,
//! SW 4.94, 2020, section 4.1, p. 1241-1275), without the operations that work in synchronous
//! actions only, but for its predefined procedures (`DO DELDTG`): `DELDTG`, `FTOC`, `RDISABLE`,
//! `STOPREOF` and `SYNFCT` (840D sl NC-Programmierung, SW 4.92, 2019, p. 1269-1270). `GOTOS`, the
//! jump to the start of the program, is in 840D sl/828D Arbeitsvorbereitung (2013), p. 96-97;
//! `LOCK`, `UNLOCK` and `RESET` are in the list of predefined procedures (SW 4.94, p. 1331). A name
//! that is not on a list is a possible program, and so are, on purpose: `EXECSTRING` (it runs the
//! line in a string, p. 1255), `SETINT` (it names the program of an interrupt, p. 1270), and
//! `F_HEAD`, `E_HEAD` and `HOME`, which are in no manual at hand.

use crate::lex::CompiledProfile;

/// What a name is that the code data does not know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlName {
    /// A statement of the control that moves no axis and runs no program.
    Setting,
    /// A statement of the control, no program, that can move an axis, change the tool or leave
    /// the program (`COUPON`, `EXECTAB`, `TCA`, `RETB`).
    Action,
    /// A cycle of the control that machines, measures or moves the tool, so it may tap as well.
    Cycle,
    /// None of these: a program of the user's, or a statement of the machine builder.
    Unknown,
}

/// Operations of the types P, F and G, the axis-specific diameter words, the marks of a program
/// group and the cycles that calculate or write a log only (`CYCLE116`, `CYCLE119`, `CYCLE150`).
/// `WORKPIECE` stands on p. 1006-1008. `WALCS0` and `GFRAME0` go on with every number.
const SETTINGS: &str = "\
    ABS ACOS ACTBLOCNO ADDFRAME ADISPOSA ASIN ATAN2 AUXFUDEL AUXFUDELG AUXFUMSEQ AUXFUSYNC \
    AXCTSWEC AXNAME AXSTRING AXTOCHAN AXTOSPI BAUTO BNAT BOUND BRISKA BTAN CADAPTOF CADAPTON \
    CALCDAT CALCFIR CALCPOSI CALLPATH CANCEL CDOF CDOF2 CDON CFINE CHANDATA CHKDM CHKDNO \
    CLRINT CMIRROR COLLPAIR CONTDCON CONTPRON CORRTC CORRTRAFO COS COUPDEF COUPDEL COUPRES CP \
    CPRECOF CPRECON CPROT CPROTDEF CROT CRPL CSCALE CTAB CTABDEF CTABDEL CTABEND CTABEXISTS \
    CTABFNO CTABFPOL CTABFSEG CTABID CTABINV CTABISLOCK CTABLOCK CTABMEMTYP CTABMPOL CTABMSEG \
    CTABNO CTABNOMEM CTABPERIOD CTABPOL CTABPOLID CTABSEG CTABSEGID CTABSEV CTABSSV CTABTEP \
    CTABTEV CTABTMAX CTABTMIN CTABTSP CTABTSV CTABUNLOCK CTRANS CUTCONOF CUTCONON CUT3DCD \
    CUT2DD CUT2DF CUT3DF CUT2DFD CUT3DFD CUT3DFF CUT3DFS CYCLE75 CYCLE116 CYCLE119 CYCLE150 \
    DELAYFSTOF DELAYFSTON DELDL DELDTG DELETE DELMLOWNER DELMLRES DELMT DELOBJ DELT DELTC DELTOOLENV \
    DIACYCOFA DIAM90A DIAMCHAN DIAMCHANA DIAMOFA DIAMONA DISABLE DRIVE DRIVEA DZERO EAUTO \
    EGDEF EGDEL EGOFC ENABLE ENAT ESRR ESRS ETAN EXECUTE EXP EXTCLOSE EXTOPEN FCTDEF FCUB \
    FENDNORM FGROUP FIFOCTRL FILEDATE FILEINFO FILESIZE FILESTAT FILETIME FLIN FNORM FPR \
    FPRAOF FPRAON FTOC FTOCOF FTOCON GEOAX GET GETACTT GETACTTD GETD GETDNO GETEXET GETFREELOC \
    GETSELT GETT GETTCOR GETTENV GETVARAP GETVARDFT GETVARLIM GETVARPHU GETVARTYP GOTOS GROUP_ADDEND \
    GROUP_BEGIN GROUP_END GWPSOF GWPSON ICYCOF ICYCON INDEX INTERSEC INVFRAME IPOBRKA IPTRLOCK \
    IPTRUNLOCK ISAXIS ISFILE ISNUMBER ISVAR JERKA LENTOAX LFOF LFON LFPOS LFTXT LFWP LN LOCK \
    MASLDEF MASLDEL MATCH MAXVAL MEAFRAME MEASURE MINDEX MINVAL MMC MODAXVAL NAMETOINT NEWCONF \
    NEWMT NEWT NPROT NPROTDEF NUMBER ORIAXPOS ORIC ORICONCCW ORICONCW ORICONIO ORICONTO \
    ORICURVE ORID ORIPATHS ORIROTA ORIROTC ORIROTR ORIROTT ORISOF ORISOLH ORISON OSC OSD OSOF \
    OSS OSSE OST PDELAYOF PDELAYON POLFMASK POLFMLIN POLYPATH POSRANGE POT PRESETON PRESETONS \
    PROTA PROTD PROTS PTP PTPG0 PTPWOC PUNCHACC RDISABLE READ RELEASE RESET RESETMON RINDEX RMB RME RMI RMN \
    ROUND ROUNDUP RTLIOF RTLION SETAL SETDNO SETMTH SETPIECE SETTA SETTCOR SETTIA SIN SIRELIN \
    SIRELOUT SIRELTIME SOFTA SPATH SPCOF SPCON SPI SPIF1 SPIF2 SPLINEPATH SPOF SPRINT SQRT \
    STARTFIFO STOPFIFO STOPREOF STRINGIS STRLEN SUBSTR SUPD SYNFCT TAN TANG TANGDEL TCOABS TCOFR TCOFRX TCOFRY \
    TCOFRZ TLIFT TMOF TMON TOLOWER TOOLENV TOOLGNT TOOLGT TOUPPER TOWBCS TOWKCS TOWMCS TOWSTD \
    TOWTCS TOWWCS TRACON TRAFOON TRUNC UNLOCK UPATH WAITC WAITENC WAITP WAITS WALIMOF WALIMON \
    WORKPIECE WRITE WRTPR";

/// Couplings, overlaid movements, the magazine, tool selection by place, and the kinds of
/// movement and repositioning; the cycles that set a dresser, adapt to the load or tune an axis.
const ACTIONS: &str = "\
    ASPLINE AXCTSWE AXCTSWED BSPLINE CANCELSUB CORROF COUPOF COUPOFS COUPON COUPONC CSPLINE \
    CYCLE401 CYCLE435 CYCLE750 CYCLE751 CYCLE752 CYCLE753 CYCLE754 CYCLE755 CYCLE756 CYCLE757 \
    CYCLE758 CYCLE759 CYCLE782 DRFOF EGOFS EGON EGONSYN EGONSYNE EXECTAB INVCCW INVCW LEADOF \
    LEADON MASLOF MASLOFS MASLON MVTOOL OEMIPO1 OEMIPO2 POLFA POLY PON PONS POSM POSMT PUTFTOC \
    PUTFTOCF REPOSA REPOSH REPOSHA REPOSL REPOSQ REPOSQA RETB SON SONS TANGOF TANGON TCA TCI \
    TML TOFFOF TOFFON TRAILOF TRAILON _TCA";

/// The other operations of the types C (T) and C (M). From the cycles manual of the 840D (2008,
/// index, p. 425-426): `CYCLE73`, `CYCLE75` (it hands the island over to `CYCLE73`), `CYCLE950`,
/// `POCKET1` and `POCKET2`; from the notes on the cycle packages of SW 4.7 SP2 (2015, p. 10 and
/// 23): `CYCLE400`, `CYCLE401` and `CYCLE807`.
const CYCLES: &str = "\
    CYCLE60 CYCLE63 CYCLE64 CYCLE73 CYCLE400 CYCLE495 CYCLE802 CYCLE806 CYCLE807 CYCLE830 \
    CYCLE899 CYCLE950 CYCLE961 CYCLE971 CYCLE973 CYCLE974 CYCLE976 CYCLE977 CYCLE978 CYCLE979 \
    CYCLE982 CYCLE994 CYCLE995 CYCLE996 CYCLE997 CYCLE998 CYCLE4071 CYCLE4072 CYCLE4073 \
    CYCLE4074 CYCLE4075 CYCLE4077 CYCLE4078 CYCLE4079 CYCLE9960 POCKET1 POCKET2";

/// Whether `name` is a word that a synchronized action is made of: how often its condition is asked,
/// and `DO` in front of what it does (840D sl NC-Programmierung, SW 4.92, 2019, p. 968).
pub fn is_action_word(name: &str, cp: &CompiledProfile) -> bool {
    let words = ["WHEN", "WHENEVER", "FROM", "EVERY", "DO"];
    cp.profile.get("grammar").as_str() == Some("sinumerik")
        && words.contains(&name.to_uppercase().as_str())
}

/// What `name` is on the control of `cp`. Ask the code data first: the names it has are not here.
/// On every control but a Sinumerik the answer is [`ControlName::Unknown`].
pub fn control_name(name: &str, cp: &CompiledProfile) -> ControlName {
    if cp.profile.get("grammar").as_str() != Some("sinumerik") {
        return ControlName::Unknown;
    }
    let name = name.to_uppercase();
    let is_in = |list: &str, name: &str| list.split_ascii_whitespace().any(|known| known == name);
    let head = name.trim_end_matches(|c: char| c.is_ascii_digit());
    if is_in(SETTINGS, &name) || (head != name && ["WALCS", "GFRAME"].contains(&head)) {
        ControlName::Setting
    } else if is_in(ACTIONS, &name) {
        ControlName::Action
    } else if is_in(CYCLES, &name) {
        ControlName::Cycle
    } else {
        ControlName::Unknown
    }
}
