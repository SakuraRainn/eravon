// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;
import {Test, console2, Vm} from "forge-std/Test.sol";
import {GaleedSplit, Share} from "../src/GaleedSplit.sol";
import {IdleToken, SenderFeeToken, Token, HeavyToken} from "./GaleedSplit.t.sol";

interface ISplit { function release(address token) external; }

/// galeed.payout/1 section 8 and CODEHASH.md, sentence by sentence: the
/// figures and the thresholds the text states, measured against the bytes.

/// One token with every switch: what moves, what is answered, fees, a block
/// list, payees whose transfer burns all gas, a set gas cost, an arrival in
/// the middle, a fall of its own; every transfer writes a digest and a fee
/// collector and emits a log, so that anything left behind shows.
contract Any {
    event Moved(address from, address to, uint256 a);
    mapping(address => uint256) public balanceOf;
    mapping(address => uint256) public mode; // 0 plain 1 reverts 2 burns all gas
    bytes32 public digest;
    bytes public answer;
    int256 public skew;          // moved = amount + skew
    bool public still;           // moves nothing
    uint256 public outFee;       // taken out of the amount, bps
    uint256 public topFee;       // taken from the sender on top, bps
    uint256 public arrive;       // credited to the sender in the middle
    uint256 public fall;         // taken from the sender for the token's own reason
    uint256 public extra;        // gas
    address constant COLLECTOR = address(0xFEE);
    function mint(address to, uint256 a) external { balanceOf[to] += a; }
    function burn(address to, uint256 a) external { balanceOf[to] -= a; }
    function setAnswer(bytes calldata a) external { answer = a; }
    function setMode(address p, uint256 m) external { mode[p] = m; }
    function setExtra(uint256 e) external { extra = e; }
    function setMoves(bool still_, int256 skew_) external { still = still_; skew = skew_; }
    function setFees(uint256 o, uint256 t) external { outFee = o; topFee = t; }
    function setMiddle(uint256 a, uint256 f) external { arrive = a; fall = f; }
    function transfer(address to, uint256 a) external {
        uint256 g0 = gasleft(); uint256 e = extra;
        if (e != 0) while (g0 - gasleft() < e) {}
        digest = keccak256(abi.encode(digest, msg.sender, to, a));
        emit Moved(msg.sender, to, a);
        if (!still) {
            uint256 m = uint256(int256(a) + skew);
            uint256 t = a * topFee / 10_000; uint256 o = m * outFee / 10_000;
            balanceOf[msg.sender] -= m + t; balanceOf[to] += m - o;
            if (t + o != 0) balanceOf[COLLECTOR] += t + o;
        }
        if (arrive != 0) balanceOf[msg.sender] += arrive;
        if (fall != 0) balanceOf[msg.sender] -= fall;
        uint256 k = mode[to];
        if (k == 1) revert("refused");
        if (k == 2) assembly { invalid() }
        bytes memory r = answer;
        assembly { return(add(r, 32), mload(r)) }
    }
}
/// a plain ERC-20, nothing else in it, for the gas figures
contract Plain {
    mapping(address => uint256) public balanceOf;
    mapping(address => bool) public blocked;
    function mint(address to, uint256 a) external { balanceOf[to] += a; }
    function setBlocked(address p) external { blocked[p] = true; }
    function transfer(address to, uint256 a) external returns (bool) {
        require(!blocked[to], "blocked");
        balanceOf[msg.sender] -= a; balanceOf[to] += a; return true;
    }
}

contract GaleedSplitTextTest is Test {
    address constant DEP = 0x4e59b44847b379578588920cA78FbF26c0B4956C;
    GaleedSplit split;
    Any any; Plain plain; HeavyToken heavy; Token suiteTok; Token suiteBl;
    GaleedSplit[9] inst;  // n rows of 1000 bps, rest = judge
    address judge = address(0x1D); address a1 = address(0xB0); address a2 = address(0x6D);
    Plain[3] bl;          // 0: first row blocked, 1: rest blocked, 2: everyone blocked
    Any burnFirst; Any burnAll; Any burnBut;

    function _tok() internal returns (Any t) { t = new Any(); t.setAnswer(abi.encode(true)); }
    function setUp() public {
        vm.etch(DEP, hex"7fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffe03601600081602082378035828234f58015156039578182fd5b8082525050506014600cf3");
        (bool ok, bytes memory out) = DEP.call(abi.encodePacked(keccak256("galeed/split"), vm.getCode("GaleedSplit.sol:GaleedSplit")));
        require(ok && out.length == 20);
        split = GaleedSplit(address(bytes20(out)));
        any = _tok(); plain = new Plain(); heavy = new HeavyToken(); suiteTok = new Token(); suiteBl = new Token(); suiteBl.setBlocked(address(0x4000), true);
        for (uint256 k; k < 3; k++) bl[k] = new Plain();
        burnFirst = _tok(); burnAll = _tok(); burnBut = _tok();
        bl[0].setBlocked(address(0x4000)); bl[1].setBlocked(judge); bl[2].setBlocked(judge);
        burnFirst.setMode(address(0x4000), 2); burnAll.setMode(judge, 2);
        for (uint160 k; k < 8; k++) { bl[2].setBlocked(address(0x4000 + k)); burnAll.setMode(address(0x4000 + k), 2); burnBut.setMode(address(0x4000 + k), 2); }
        for (uint256 n = 1; n <= 8; n++) {
            Share[] memory s = new Share[](n);
            for (uint256 k = 0; k < n; k++) s[k] = Share(address(uint160(0x4000 + k)), 1000);
            address i = split.open(s, judge); inst[n] = GaleedSplit(i);
            plain.mint(i, 1e18); suiteTok.mint(i, 1e18); suiteBl.mint(i, 1e18); heavy.mint(i, 1e18); burnFirst.mint(i, 1e18); burnAll.mint(i, 1e18); burnBut.mint(i, 1e18);
            for (uint256 k; k < 3; k++) bl[k].mint(i, 1e18);
        }
    }
    function _one(address p, uint16 b) internal pure returns (Share[] memory s) { s = new Share[](1); s[0] = Share(p, b); }
    function _two(address p, uint16 b, address q, uint16 c) internal pure returns (Share[] memory s) { s = new Share[](2); s[0] = Share(p, b); s[1] = Share(q, c); }

    // ---------------- probes: run, read, and revert ----------------
    function probe(address i, address t, uint256 g, uint256 n) external {
        (bool ok, bytes memory r) = i.call{gas: g}(abi.encodeCall(GaleedSplit.release, (t)));
        uint256 owed = GaleedSplit(i).owed(judge, t);
        for (uint160 k; k < n; k++) owed += GaleedSplit(i).owed(address(0x4000 + k), t);
        bytes memory x = abi.encode(ok, r.length, r.length >= 4 ? bytes4(r) : bytes4(0), owed);
        assembly { revert(add(x, 32), mload(x)) }
    }
    function _p(uint256 n, address t, uint256 g) internal returns (bool ok, uint256 len, bytes4 e, uint256 owed) {
        address i = address(inst[n]);
        vm.cool(i); vm.cool(address(split)); vm.cool(t);
        (, bytes memory r) = address(this).call(abi.encodeCall(this.probe, (i, t, g, n)));
        return abi.decode(r, (bool, uint256, bytes4, uint256));
    }
    function _least(uint256 n, address t) internal returns (uint256 hi) {
        uint256 lo = 21_000; hi = 12_000_000; bool ok;
        while (hi - lo > 1) { uint256 m = (lo + hi) / 2; (ok,,,) = _p(n, t, m); if (ok) hi = m; else lo = m; }
    }
    uint256[4] NS = [uint256(1), 2, 4, 8];

    function _uses(uint256 n, address t) internal {
        uint256 id = vm.snapshotState();
        vm.cool(address(inst[n])); vm.cool(address(split)); vm.cool(t);
        uint256 g = gasleft(); inst[n].release(t); g -= gasleft();
        console2.log("   uses", g);
        vm.revertToState(id);
    }
    function test_gasFigures() public {
        for (uint256 j; j < 4; j++) {
            uint256 n = NS[j];
            uint256 all = _least(n, address(plain));
            console2.log("rows", n, "| pays all from", all);
            (, uint256 len, bytes4 e,) = _p(n, address(plain), all - 1);
            assertEq(len, 4); assertEq(e, GaleedSplit.LowGas.selector);
            // where the refusal stops carrying LowGas
            uint256 lo = 100; uint256 hi = all - 1;
            while (hi - lo > 1) { uint256 m = (lo + hi) / 2; (, len,,) = _p(n, address(plain), m); if (len == 4) hi = m; else lo = m; }
            console2.log("   LowGas from (below: no data)", hi);
            console2.log("   keeps part of first row blocked / rest blocked / all blocked", _least(n, address(bl[0])), _least(n, address(bl[1])), _least(n, address(bl[2])));
            console2.log("   first row burns / all burn", _least(n, address(burnFirst)), _least(n, address(burnAll)));
            _uses(n, address(plain)); 
            console2.log("   the suite's Token: pays all from / keeps the first row from", _least(n, address(suiteTok)), _least(n, address(suiteBl)));
            _uses(n, address(suiteTok));
        }
    }

    /// the gas each payment's call is given: the CALL steps an instance makes to itself
    function _calls(uint256 n, address t, uint256 g) internal returns (uint256[] memory given, bool ok) {
        uint256 id = vm.snapshotState();
        address i = address(inst[n]);
        vm.cool(i); vm.cool(address(split)); vm.cool(t);
        vm.startDebugTraceRecording();
        (ok,) = i.call{gas: g}(abi.encodeCall(GaleedSplit.release, (t)));
        Vm.DebugStep[] memory st = vm.stopAndReturnDebugTraceRecording();
        uint256 c; given = new uint256[](n + 1);
        for (uint256 k; k < st.length; k++) if (st[k].opcode == 0xf1 && st[k].stack[1] == uint256(uint160(i)) && st[k].contractAddr != address(this)) given[c++] = st[k].stack[0];
        assembly { mstore(given, c) }
        vm.revertToState(id);
    }
    // ---------------- what counts as made; what an undone one leaves ----------------
    function _word1(bytes memory a) internal pure returns (bool w) { if (a.length >= 32) assembly { w := eq(mload(add(a, 32)), 1) } }
    function _own(Vm.Log[] memory l, address i) internal pure returns (Vm.Log[] memory o) { uint256 c; o = new Vm.Log[](l.length); for (uint256 k; k < l.length; k++) if (l[k].emitter == i) o[c++] = l[k]; assembly { mstore(o, c) } }
    function _check(bytes memory ans, uint256 moves, bool rev, uint256 arrive) internal {
        // moves: 0 nothing, 1 amount-1, 2 amount, 3 amount+1
        Any t = new Any(); GaleedSplit i = inst[1]; address p = address(0x4000);
        t.setAnswer(ans); t.setMoves(moves == 0, int256(moves) - 2); t.setMiddle(arrive, 0); t.setFees(300, 0);
        if (rev) t.setMode(p, 1);
        t.setMode(judge, 1); // only the first payment is under test
        t.mint(address(i), 100_000);
        uint256 fell = moves == 0 ? 0 : 10_000 + moves - 2;
        bool yes = ans.length == 0 || _word1(ans);
        bool made = !rev && (yes || fell >= 10_000 + arrive);
        vm.recordLogs(); i.release(address(t));
        Vm.Log[] memory l = _own(vm.getRecordedLogs(), address(i));
        assertEq(i.owed(p, address(t)), made ? 0 : 10_000);
        if (made) {
            assertEq(l.length, 2); assertEq(l[0].topics[0], GaleedSplit.Paid.selector); assertEq(l[0].topics[2], bytes32(uint256(uint160(p))));
            assertEq(t.balanceOf(address(i)), 100_000 - fell + arrive);
        } else {
            assertEq(l.length, 2, "Held twice"); assertEq(l[0].topics[0], GaleedSplit.Held.selector); assertEq(abi.decode(l[0].data, (uint256)), 10_000);
            assertEq(t.balanceOf(address(i)), 100_000); assertEq(t.balanceOf(p), 0); assertEq(t.balanceOf(address(0xFEE)), 0);
            assertEq(t.digest(), bytes32(0), "the books stand as before");
        }
    }
    function test_everyAnswerAndEveryMove() public {
        bytes[9] memory a = [bytes(""), abi.encode(true), abi.encodePacked(uint256(1), hex"dead"), abi.encodePacked(new bytes(30), hex"01"),
            abi.encode(uint256(2)), abi.encode(false), abi.encode(type(uint256).max), hex"01", abi.encode(false, true)];
        for (uint256 k; k < 9; k++) for (uint256 m; m < 4; m++) for (uint256 r; r < 2; r++) for (uint256 v; v < 3; v++) _check(a[k], m, r == 1, v);
    }
    function testFuzz_answers(bytes calldata x, uint8 shape, uint8 moves, bool rev, uint8 arrive) public {
        bytes memory a = shape % 4 == 0 ? bytes(x) : shape % 4 == 1 ? abi.encodePacked(uint256(1), x) : shape % 4 == 2 ? abi.encodePacked(uint256(0), x) : new bytes(uint256(shape) % 40);
        _check(a, moves % 4, rev, arrive);
    }
    function test_noCode() public {
        vm.expectRevert(GaleedSplit.NoBalance.selector); inst[1].release(address(0xdead));
        vm.expectRevert(GaleedSplit.NoBalance.selector); inst[1].release(address(inst[1]));
        vm.expectRevert(GaleedSplit.NoBalance.selector); inst[1].release(address(split));
    }

    // ---------------- §8.2 ----------------
    function test_booksUnmovedYetNotKept() public {
        IdleToken t = new IdleToken(); GaleedSplit i = inst[1]; t.mint(address(i), 1000);
        i.release(address(t));
        assertEq(t.balanceOf(address(i)), 1000, "the token's books stand as before");
        assertEq(i.owed(address(0x4000), address(t)), 0, "and the part is not kept");
        assertEq(i.owed(judge, address(t)), 0);
    }
    function test_aFallOfItsOwnIsTakenForThePayment() public {
        Any t = new Any(); t.setAnswer(abi.encode(false)); t.setMoves(true, 0); t.setMiddle(0, 500);
        GaleedSplit i = GaleedSplit(split.open(_one(a1, 5000), judge));
        t.mint(address(i), 1000); i.release(address(t));
        assertEq(t.balanceOf(a1), 0); assertEq(i.owed(a1, address(t)), 0); assertEq(i.owed(judge, address(t)), 0); assertEq(t.balanceOf(address(i)), 0);
    }
    /// an earlier payee kept, the last paid: the fee comes out of the EARLIER one's kept part
    function test_senderFeeComesOutOfAnEarlierKeptPart() public {
        Any t = _tok(); t.setFees(0, 100);
        GaleedSplit i = GaleedSplit(split.open(_one(a1, 5000), judge));
        t.setMode(a1, 1); t.mint(address(i), 1000); i.release(address(t));
        assertEq(t.balanceOf(judge), 500, "the last payee is paid"); assertEq(i.owed(a1, address(t)), 500);
        assertEq(t.balanceOf(address(i)), 495, "the fee came out of what is kept for the row before it");
        t.setMode(a1, 0); i.release(address(t)); assertEq(t.balanceOf(a1), 0);
    }
    function test_senderFeeLastPayeeOverManyRounds() public {
        Any t = _tok(); t.setFees(0, 100);
        GaleedSplit i = GaleedSplit(split.open(_two(a1, 3000, a2, 2000), judge)); uint256 sent;
        for (uint256 k; k < 300; k++) { uint256 d = 1000 + uint256(keccak256(abi.encode(k))) % 1e6; t.mint(address(i), d); sent += d; i.release(address(t)); }
        console2.log("sent / rows / rest", sent, t.balanceOf(a1) + t.balanceOf(a2), t.balanceOf(judge));
        assertEq(t.balanceOf(judge), 0);
    }
    function test_falseAnswerWithEitherFeeIsPaidOnce() public {
        for (uint256 k; k < 2; k++) {
            Any t = new Any(); t.setAnswer(abi.encode(false)); if (k == 0) t.setFees(100, 0); else t.setFees(0, 100);
            GaleedSplit i = GaleedSplit(split.open(_one(a1, 5000), judge)); t.mint(address(i), 1000); i.release(address(t));
            assertEq(i.owed(a1, address(t)), 0); assertEq(t.balanceOf(a1), k == 0 ? 495 : 500);
        }
    }
    /// arrival under a non-true answer, the token taking as much from the sender on top: not undone
    function test_arrivalCoveredByAFeeOnTopIsNotUndone() public {
        Any t = new Any(); t.setAnswer(abi.encode(false)); t.setFees(0, 100); t.setMiddle(5, 0);
        GaleedSplit i = GaleedSplit(split.open(_one(a1, 5000), judge)); t.mint(address(i), 1000); i.release(address(t));
        assertEq(t.balanceOf(a1), 500); assertEq(i.owed(a1, address(t)), 0); assertEq(t.balanceOf(address(i)), 500 - 5 + 5);
    }
    /// random life: conservation, nobody paid beyond its due, kept sum = balance
    function testFuzz_life(uint256 seed) public {
        Any t = _tok(); GaleedSplit i = GaleedSplit(split.open(_two(a1, 3000, a2, 2000), judge));
        address[3] memory p = [a1, a2, judge]; uint256[3] memory want;
        for (uint256 r; r < 12; r++) {
            uint256 x = uint256(keccak256(abi.encode(seed, r))); uint256 d = x % 1e9;
            uint256 k = (x >> 40) % 3; t.setAnswer(k == 0 ? abi.encode(false) : k == 1 ? bytes("") : abi.encode(true));
            for (uint256 q; q < 3; q++) t.setMode(p[q], (x >> (50 + 8 * q)) % 3);
            t.mint(address(i), d); want[0] += d * 3000 / 10_000; want[1] += d * 2000 / 10_000; want[2] += d - d * 3000 / 10_000 - d * 2000 / 10_000;
            uint256 g = 200_000 + (x >> 90) % 4_000_000; uint256 bal = t.balanceOf(address(i)); bytes32 dig = t.digest();
            (bool ok,) = address(i).call{gas: g}(abi.encodeCall(GaleedSplit.release, (address(t))));
            if (!ok) { assertEq(t.balanceOf(address(i)), bal); assertEq(t.digest(), dig); i.release{gas: 20_000_000}(address(t)); }
            uint256 kept;
            for (uint256 q; q < 3; q++) { uint256 o = i.owed(p[q], address(t)); kept += o; assertEq(t.balanceOf(p[q]) + o, want[q]); if (t.mode(p[q]) == 0) assertEq(o, 0); }
            assertEq(t.balanceOf(address(i)), kept);
        }
    }
    function test_nativeCoinByNoCall() public {
        vm.deal(address(this), 100 ether);
        Share[] memory s = _one(a1, 5000);
        bytes[10] memory d = [bytes(""), hex"12345678", abi.encodeCall(GaleedSplit.open, (s, judge)), abi.encodeCall(GaleedSplit.addressOf, (s, judge)), abi.encodeCall(GaleedSplit.termsOf, (a1)),
            abi.encodeCall(GaleedSplit.init, (s, judge)), abi.encodeCall(GaleedSplit.terms, ()), abi.encodeCall(GaleedSplit.owed, (a1, a2)), abi.encodeCall(GaleedSplit.release, (address(plain))), abi.encodeCall(GaleedSplit.pay, (a1, a2, 1))];
        for (uint256 k; k < 10; k++) for (uint256 w; w < 2; w++) {
            address to = w == 0 ? address(split) : address(inst[1]);
            vm.prank(k == 9 ? to : k == 5 ? address(split) : address(this)); vm.deal(k == 9 ? to : address(split), 1 ether);
            (bool ok,) = to.call{value: 1}(d[k]); assertFalse(ok);
        }
    }
    /// a row whose part is nothing, and a repeated payee, still count as a part in the division
    function test_positionsNotTriedStillCount() public {
        GaleedSplit i = GaleedSplit(split.open(_two(a1, 5000, a1, 5000), judge));
        Plain t = new Plain(); t.setBlocked(a1); t.mint(address(i), 1000);
        (bool ok,) = address(i).call{gas: 1_100_000}(abi.encodeCall(GaleedSplit.release, (address(t))));
        assertFalse(ok, "one address to try, three positions reserved for");
        i.release{gas: 1_250_000}(address(t)); assertEq(i.owed(a1, address(t)), 1000);
    }
    function test_beforeCancunWhatAnswers() public {
        string[2] memory f = ["shanghai", "paris"];
        for (uint256 k; k < 2; k++) {
            vm.setEvmVersion(f[k]); bool ok; bytes memory r; Share[] memory s = _one(a1, 321);
            bytes[6] memory d = [abi.encodeCall(GaleedSplit.open, (s, judge)), abi.encodeCall(GaleedSplit.addressOf, (s, judge)), abi.encodeCall(GaleedSplit.termsOf, (address(0xabc))), abi.encodeCall(GaleedSplit.termsOf, (address(inst[2]))), abi.encodeCall(GaleedSplit.owed, (a1, a2)), abi.encodeCall(GaleedSplit.terms, ())];
            string[6] memory nm = ["open", "addressOf", "termsOf other", "termsOf instance", "owed", "terms"];
            for (uint256 q; q < 6; q++) { (ok, r) = address(split).call{gas: 3_000_000}(d[q]); console2.log(f[k], nm[q], ok, r.length); }
            (ok, r) = address(inst[1]).call{gas: 3_000_000}(abi.encodeCall(GaleedSplit.release, (address(plain)))); console2.log(f[k], "release", ok);
        }
        vm.setEvmVersion("cancun");
    }
    function testFuzz_termsOfEveryAddress(address x, bytes calldata code, bytes32 v, bool proxy) public {
        vm.assume(x != address(split) && x != address(vm) && x != address(this)); assumeNotPrecompile(x);
        for (uint256 n = 1; n <= 8; n++) vm.assume(x != address(inst[n]));
        vm.assume(proxy || code.length == 0 || code[0] != 0xef); vm.etch(x, proxy ? address(inst[1]).code : code); vm.store(x, bytes32(0), v);
        (bool ok, bytes memory r) = address(split).staticcall{gas: 100_000}(abi.encodeCall(GaleedSplit.termsOf, (x)));
        assertTrue(ok); assertEq(r, abi.encode(new Share[](0), address(0)));
    }
    /// a payment's call of exactly 300,000: the heaviest transfer it makes, the instance and token warm as in a release
    function payProbe(address i, uint256 e) external returns (bool ok) {
        heavy.setExtra(e); vm.cool(address(heavy)); vm.cool(i); vm.cool(address(split));
        heavy.balanceOf(i); GaleedSplit(i).owed(judge, address(heavy));
        vm.prank(i); (ok,) = i.call{gas: 300_000}(abi.encodeCall(GaleedSplit.pay, (address(heavy), address(0x4000), 1e17)));
    }
    function test_whatACallOf300000Pays() public {
        uint256 lo = 1; uint256 hi = 400_000; uint256 id = vm.snapshotState();
        while (hi - lo > 100) { uint256 m = (lo + hi) / 2; bool ok = this.payProbe(address(inst[1]), m); vm.revertToState(id); if (ok) lo = m; else hi = m; }
        console2.log("heaviest extra a 300,000 call pays", lo);
    }
    /// the gas a release uses inside the call to the instance, the payees never having held the token
    function usedBy(address i, address t) external { vm.cool(i); vm.cool(address(split)); vm.cool(t); GaleedSplit(i).release(t); uint256 g = vm.lastCallGas().gasTotalUsed; assembly { mstore(0, g) revert(0, 32) } }
    function _used(uint256 n, address t) internal returns (uint256) { (, bytes memory r) = address(this).call(abi.encodeCall(this.usedBy, (address(inst[n]), t))); return abi.decode(r, (uint256)); }
    /// CODEHASH.md's figures as equalities
    function test_codehashFigures() public {
        uint256[4] memory uses = [uint256(152_680), 209_382, 323_269, 552_975];
        uint256[4] memory all = [uint256(269_107), 381_371, 605_899, 1_054_956]; uint256[4] memory keep = [uint256(806_750), 1_187_835, 1_950_006, 3_474_348];
        for (uint256 j; j < 4; j++) { assertEq(_used(NS[j], address(suiteTok)), uses[j]); assertEq(_least(NS[j], address(suiteTok)), all[j]); assertEq(_least(NS[j], address(suiteBl)), keep[j]); }
    }
    /// the same figures under the gas schedules of Cancun, Prague, and Osaka
    function _figs(string memory f) internal returns (bytes32) {
        vm.setEvmVersion(f); uint256[20] memory v; uint256 c;
        for (uint256 j; j < 4; j++) { uint256 n = NS[j]; v[c++] = _used(n, address(suiteTok));
            v[c++] = _least(n, address(suiteTok)); v[c++] = _least(n, address(suiteBl)); v[c++] = _least(n, address(bl[0])); v[c++] = _least(n, address(plain)); }
        vm.setEvmVersion("cancun"); return keccak256(abi.encode(v));
    }
    function test_figuresUnderThreeSchedules() public { bytes32 a = _figs("cancun"); assertEq(_figs("prague"), a); assertEq(_figs("osaka"), a); }
    /// a release that keeps a later part alone goes through from less than one that keeps an earlier part
    function test_laterPartFromLess() public {
        for (uint256 n = 1; n <= 8; n++) { uint256 prev = type(uint256).max; for (uint256 k; k <= n; k++) { Token t = new Token(); t.mint(address(inst[n]), 1e18); t.setBlocked(k < n ? address(uint160(0x4000 + k)) : judge, true); uint256 g = _least(n, address(t)); assertLt(g, prev); prev = g; } }
    }
    /// the creation code deploys under Shanghai's rules, where its PUSH0 is known
    function test_deploysUnderShanghai() public { vm.setEvmVersion("shanghai"); (bool b, bytes memory q) = DEP.call{gas: 5_000_000}(abi.encodePacked(keccak256("third salt"), vm.getCode("GaleedSplit.sol:GaleedSplit"))); vm.setEvmVersion("cancun"); assertTrue(b && q.length == 20 && address(bytes20(q)).code.length == 4076); }
    function test_deployBeforeShanghai() public {
        bytes memory c = abi.encodePacked(keccak256("other salt"), vm.getCode("GaleedSplit.sol:GaleedSplit"));
        vm.setEvmVersion("paris"); (bool a, bytes memory r) = DEP.call{gas: 5_000_000}(c); a = a && r.length == 20 && address(bytes20(r)).code.length > 0;
        vm.setEvmVersion("shanghai"); (bool b, bytes memory q) = DEP.call{gas: 5_000_000}(c); b = b && q.length == 20 && address(bytes20(q)).code.length > 0;
        console2.log("deploys at paris / shanghai", a, b); vm.setEvmVersion("cancun");
    }
    /// heavy token, the least gas keeps it, more gas pays it
    function test_heavierIsKeptThenPaid() public {
        heavy.setExtra(400_000); uint256 g = _least(1, address(heavy)); (,,, uint256 o) = _p(1, address(heavy), g); assertEq(o, 1e18);
        inst[1].release{gas: g}(address(heavy)); inst[1].release{gas: 3 * g}(address(heavy)); assertEq(heavy.balanceOf(judge), 9e17);
    }
}
