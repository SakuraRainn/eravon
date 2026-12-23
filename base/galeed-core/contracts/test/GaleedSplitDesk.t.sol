// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;
import {Test, console2, Vm} from "forge-std/Test.sol";
import {GaleedSplit, Share} from "../src/GaleedSplit.sol";
import {Any, Plain} from "./GaleedSplitText.t.sol";

/// galeed.payout/1 sections 8 and 12 where they speak to a desk: the least
/// gas of a release pinned as equalities, a token that does not answer
/// balanceOf, a token that debits the sender more by rounding, a payee that
/// accepts in a simulation and refuses on the chain.

contract Sink { fallback() external { assembly { invalid() } } }
/// payee modes: 0 takes, 1 refuses, 2 burns everything, 3 burns nearly everything and takes, 4 answers false unmoved
contract Modes {
    mapping(address => uint256) public balanceOf; mapping(address => uint256) public mode; Sink s = new Sink(); uint256 public weight;
    function mint(address to, uint256 a) external { balanceOf[to] += a; }
    function set(address p, uint256 m) external { mode[p] = m; }
    function transfer(address to, uint256 a) external returns (bool) {
        uint256 k = mode[to]; if (k == 4) return false;
        balanceOf[msg.sender] -= a; balanceOf[to] += a;
        if (k == 1) revert("no"); if (k == 2) assembly { invalid() }
        if (k == 3) { (bool ok,) = address(s).call{gas: gasleft() - 6000}(""); ok; }
        return true;
    }
}
/// balanceOf that reverts, answers short, or answers long
contract Bal {
    uint256 public how; bool public late; mapping(address => uint256) b; bool sent;
    constructor(uint256 h, bool l) { how = h; late = l; }
    function mint(address to, uint256 a) external { b[to] += a; }
    function balanceOf(address w) external view returns (uint256) {
        if (!late || sent) { uint256 h = how; uint256 v = b[w];
            if (h == 0) revert("x"); if (h == 1) assembly { mstore(0, v) return(0, 31) } if (h == 2) assembly { return(0, 0) }
            if (h == 3) assembly { mstore(0, v) mstore(32, 7) return(0, 64) } if (h == 4) assembly { invalid() } }
        return b[w];
    }
    function transfer(address to, uint256 a) external returns (bool) { b[msg.sender] -= a; b[to] += a; sent = true; return false; }
}
/// balances are shares of a pool; a debit rounds up to a whole share
contract PoolToken {
    mapping(address => uint256) public sh; uint256 public num; uint256 public den;
    constructor(uint256 n, uint256 d) { num = n; den = d; }
    function mint(address to, uint256 s) external { sh[to] += s; }
    function balanceOf(address w) public view returns (uint256) { return sh[w] * num / den; }
    function transfer(address to, uint256 a) external returns (bool) { uint256 s = (a * den + num - 1) / num; sh[msg.sender] -= s; sh[to] += s; return true; }
}
/// takes 1% on top always
contract TopFee {
    mapping(address => uint256) public balanceOf;
    function mint(address to, uint256 a) external { balanceOf[to] += a; }
    function transfer(address to, uint256 a) external returns (bool) { balanceOf[msg.sender] -= a + (a + 99) / 100; balanceOf[to] += a; return true; }
}
/// receiver accepts or refuses as set
contract Fickle { bool public no; function set(bool n) external { no = n; } function got() external view { require(!no); } }
contract Hooked { mapping(address => uint256) public balanceOf; address h; constructor(address h_) { h = h_; }
    function mint(address to, uint256 a) external { balanceOf[to] += a; }
    function transfer(address to, uint256 a) external returns (bool) { balanceOf[msg.sender] -= a; balanceOf[to] += a; if (to == h) Fickle(to).got(); return true; } }

/// balances are units * index / 1e18: the index up is a rescaling up, down a reverse split
contract Scaled {
    mapping(address => uint256) public raw; uint256 public idx = 1e18; mapping(address => bool) public blocked;
    function mint(address to, uint256 a) external { raw[to] += a * 1e18 / idx; }
    function rescale(uint256 i) external { idx = i; }
    function block_(address p, bool b) external { blocked[p] = b; }
    function balanceOf(address w) public view returns (uint256) { return raw[w] * idx / 1e18; }
    function transfer(address to, uint256 a) external returns (bool) { require(!blocked[to]); uint256 r = a * 1e18 / idx; raw[msg.sender] -= r; raw[to] += r; return true; }
}
/// at most `cap` a transfer, and at most one transfer of a sender in a block where `once`
contract Limited {
    mapping(address => uint256) public balanceOf; uint256 public cap; bool once; mapping(address => uint256) last;
    constructor(uint256 c, bool o) { cap = c; once = o; }
    function mint(address to, uint256 a) external { balanceOf[to] += a; }
    function lift(uint256 c) external { cap = c; }
    function transfer(address to, uint256 a) external returns (bool) {
        require(a <= cap, "size"); if (once) { require(last[msg.sender] != block.number, "block"); last[msg.sender] = block.number; }
        balanceOf[msg.sender] -= a; balanceOf[to] += a; return true;
    }
}

contract GaleedSplitDeskTest is Test {
    address constant DEP = 0x4e59b44847b379578588920cA78FbF26c0B4956C;
    GaleedSplit split; Modes m; GaleedSplit[9] inst; address judge = address(0x1D); address a1 = address(0xB0);
    function setUp() public {
        vm.etch(DEP, hex"7fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffe03601600081602082378035828234f58015156039578182fd5b8082525050506014600cf3");
        (bool ok, bytes memory out) = DEP.call(abi.encodePacked(keccak256("galeed/split"), vm.getCode("GaleedSplit.sol:GaleedSplit"))); require(ok && out.length == 20);
        split = GaleedSplit(address(bytes20(out))); m = new Modes();
        for (uint256 n = 1; n <= 8; n++) { Share[] memory s = new Share[](n); for (uint256 k; k < n; k++) s[k] = Share(address(uint160(0x4000 + k)), 1000);
            inst[n] = GaleedSplit(split.open(s, judge)); m.mint(address(inst[n]), 1e18); }
    }
    function probe(address i, address t, uint256 g, uint256 n) external {
        for (uint160 k; k <= n; k++) { address p = k < n ? address(0x4000 + k) : judge; m.balanceOf(p); m.mode(p); }
        vm.cool(i); vm.cool(address(split)); vm.cool(t);
        (bool ok, bytes memory r) = i.call{gas: g}(abi.encodeCall(GaleedSplit.release, (t)));
        uint256 bad;
        if (ok) for (uint160 k; k <= n; k++) { address p = k < n ? address(0x4000 + k) : judge; uint256 md = m.mode(p); uint256 due = k < n ? 1e17 : 1e18 - n * 1e17;
            bool taken = md == 0 || md == 3; if (GaleedSplit(i).owed(p, t) != (taken ? 0 : due) || m.balanceOf(p) != (taken ? due : 0)) bad++; }
        bytes memory x = abi.encode(ok, bad, r.length >= 4 ? bytes4(r) : bytes4(0)); assembly { revert(add(x, 32), mload(x)) }
    }
    function _p(uint256 n, uint256 g) internal returns (bool ok, uint256 bad, bytes4 e) {
        (, bytes memory r) = address(this).call(abi.encodeCall(this.probe, (address(inst[n]), address(m), g, n))); return abi.decode(r, (bool, uint256, bytes4)); }
    function _least(uint256 n) internal returns (uint256 hi) { uint256 lo = 21_000; hi = 12_000_000; while (hi - lo > 1) { uint256 x = (lo + hi) / 2; (bool ok,,) = _p(n, x); if (ok) hi = x; else lo = x; } }
    function _set(uint256 n, uint256 code, uint256 base) internal { for (uint160 k; k <= n; k++) { m.set(k < n ? address(0x4000 + k) : judge, code % base); code /= base; } }
    // gas the instance's call has when a transaction of limit 3,600,000 carries it (21,000 and the calldata, 24 nonzero and 12 zero bytes)
    uint256 constant TX = 3_600_000 - 21_000 - 24 * 16 - 12 * 4;

    function _mix(uint256 n, uint256 base) internal {
        uint256 tot = base ** (n + 1); uint256 fails; uint256 bads;
        for (uint256 c; c < tot; c++) { _set(n, c, base); (bool ok, uint256 bad,) = _p(n, TX); if (!ok) fails++; bads += bad; }
        console2.log("rows / mixes / refused", n, tot, fails); assertEq(fails, 0); assertEq(bads, 0);
    }
    /// a limit of 3,600,000 on the transaction: every mix of payees of one row and of two is paid or kept, none refused
    function test_mixOneAndTwoRows() public { _mix(1, 5); _mix(2, 5); }
    function test_simulationThenRefusal() public {
        Fickle f = new Fickle(); Hooked t = new Hooked(address(f)); Share[] memory s = new Share[](1); s[0] = Share(address(f), 5000);
        GaleedSplit i = GaleedSplit(split.open(s, judge)); t.mint(address(i), 1000);
        uint256 id = vm.snapshotState(); i.release{gas: 400_000}(address(t)); assertEq(t.balanceOf(address(f)), 500); vm.revertToState(id);
        f.set(true); vm.expectRevert(GaleedSplit.LowGas.selector); i.release{gas: 400_000}(address(t));
        i.release{gas: TX}(address(t)); assertEq(i.owed(address(f), address(t)), 500); assertEq(t.balanceOf(judge), 500);
    }
    function test_balanceNotAnswered() public {
        for (uint256 h; h < 5; h++) { Bal t = new Bal(h, false); t.mint(address(inst[1]), 1000);
            (bool ok, bytes memory r) = address(inst[1]).call{gas: 5_000_000}(abi.encodeCall(GaleedSplit.release, (address(t))));
            if (h == 3) assertTrue(ok); else { assertFalse(ok); assertEq(r, abi.encodePacked(GaleedSplit.NoBalance.selector)); } }
        for (uint256 h; h < 5; h++) { if (h == 3) continue; Bal t = new Bal(h, true); t.mint(address(inst[1]), 1000);
            (bool ok,) = address(inst[1]).call{gas: 5_000_000}(abi.encodeCall(GaleedSplit.release, (address(t))));
            console2.log("stops answering inside the payment: goes through / owed first", ok, inst[1].owed(address(0x4000), address(t))); }
    }
    /// a token that debits the sender more by rounding: the rest payee is unpaid in every release in which an
    /// earlier payment took more, and paid, arrears and all, in every release in which none did
    function test_roundingPerRelease() public {
        uint256[2][4] memory r = [[uint256(3), 2], [uint256(11), 10], [uint256(1_000_003), 1_000_000], [uint256(1_234_567), 1_000_000]];
        uint256 tookPaid; uint256 tookUnpaid; uint256 notPaid; uint256 notUnpaid;
        for (uint256 q; q < 4; q++) { PoolToken t = new PoolToken(r[q][0], r[q][1]); GaleedSplit i = inst[1];
            for (uint256 k; k < 1000; k++) {
                t.mint(address(i), 1000 + uint256(keccak256(abi.encode(q, k, "c5"))) % 1e6);
                uint256 due0 = i.owed(judge, address(t)); uint256 b0 = t.balanceOf(address(i)); uint256 kept0 = due0 + i.owed(address(0x4000), address(t));
                uint256 fresh = b0 > kept0 ? b0 - kept0 : 0; uint256 p1 = fresh * 1000 / 10_000; uint256 dueR = due0 + fresh - p1;
                uint256 s1 = t.sh(address(0x4000)); uint256 sr = t.sh(judge); uint256 si = t.sh(address(i));
                uint256 n = r[q][0]; uint256 d = r[q][1]; uint256 needSh = (p1 * d + n - 1) / n;
                uint256 after1 = (si - needSh) * n / d; bool took = after1 < b0 - p1;
                bool ownTakes = (dueR * d + n - 1) / n > si - needSh;
                i.release(address(t)); assertGt(t.sh(address(0x4000)), s1);
                bool paid = t.sh(judge) > sr;
                if (took) { if (paid) tookPaid++; else tookUnpaid++; } else if (ownTakes) { assertFalse(paid); } else { if (paid) notPaid++; else notUnpaid++; }
            } }
        assertEq(tookPaid, 0); assertEq(notUnpaid, 0); assertGt(notPaid, 0); assertGt(tookUnpaid, 0);
    }
    function _one(uint16 b) internal returns (GaleedSplit) { Share[] memory s = new Share[](1); s[0] = Share(a1, b); return GaleedSplit(split.open(s, judge)); }
    /// an amount due is paid whole, in one transfer: a token that refuses a transfer of that size keeps the
    /// payee unpaid, and what arrives meanwhile is added to the amount
    function test_capKeepsWholeAndAdds() public {
        Limited t = new Limited(600, false); GaleedSplit i = _one(5000);
        t.mint(address(i), 1000); i.release(address(t)); assertEq(t.balanceOf(a1), 500); assertEq(t.balanceOf(judge), 500);
        t.mint(address(i), 1300); i.release(address(t)); assertEq(i.owed(a1, address(t)), 650); assertEq(i.owed(judge, address(t)), 650);
        t.mint(address(i), 100); i.release(address(t)); assertEq(i.owed(a1, address(t)), 700, "added"); assertEq(t.balanceOf(a1), 500);
        t.lift(700); vm.recordLogs(); i.release(address(t)); assertEq(t.balanceOf(a1), 1200); assertEq(t.balanceOf(judge), 1200);
        Vm.Log[] memory l = vm.getRecordedLogs(); assertEq(l.length, 2); assertEq(abi.decode(l[0].data, (uint256)), 700);
    }
    /// a token that takes one transfer of a sender in a block
    function test_oneTransferABlock() public {
        Limited t = new Limited(type(uint256).max, true); GaleedSplit i = _one(5000); vm.roll(100);
        t.mint(address(i), 1000); i.release(address(t)); assertEq(t.balanceOf(a1), 500); assertEq(i.owed(judge, address(t)), 500);
        i.release(address(t)); assertEq(i.owed(judge, address(t)), 500, "same block");
        vm.roll(101); t.mint(address(i), 100); i.release(address(t)); assertEq(t.balanceOf(a1), 550); assertEq(i.owed(judge, address(t)), 550, "added");
        vm.roll(102); i.release(address(t)); assertEq(t.balanceOf(judge), 550, "nothing new for the row: the rest is paid");
    }
    /// what is kept is a number of units, which a rescaling of the token's balances leaves as it is
    function _scaled(uint256 idx) internal returns (uint256 a, uint256 j, uint256 oa) {
        Scaled t = new Scaled(); GaleedSplit i = _one(5000); t.block_(a1, true); t.mint(address(i), 1000); i.release(address(t));
        assertEq(i.owed(a1, address(t)), 500); uint256 j0 = t.raw(judge);
        t.rescale(idx); i.release(address(t));
        t.mint(address(i), 10_000); t.block_(a1, false); i.release(address(t));
        return (t.balanceOf(a1), (t.raw(judge) - j0) * idx / 1e18, i.owed(a1, address(t)));
    }
    function test_rescaledUpTheUnitsAddedAreSplitAnew() public { // 500 kept become 1000 units: 500 stay owed, 500 are split
        (uint256 a, uint256 j, uint256 o) = _scaled(2e18);
        assertEq(j, 250 + 5000, "the other payee gains"); assertEq(a, 500 + 250 + 5000); assertEq(o, 0);
    }
    function test_rescaledDownTheKeptPayeeGains() public { // 500 kept become 50 units and 500 stay owed: later money first makes up the shortage
        (uint256 a, uint256 j, uint256 o) = _scaled(1e17);
        assertEq(a, 500 + 4775, "the payee the part is kept for gains"); assertEq(j, 4775, "the other loses"); assertEq(o, 0);
    }
    function test_topFeeRestNeverPaid() public {
        TopFee t = new TopFee(); GaleedSplit i = inst[2];
        for (uint256 k; k < 300; k++) { t.mint(address(i), 1 + uint256(keccak256(abi.encode(k))) % (k % 2 == 0 ? 20 : 1e6)); i.release(address(t)); assertEq(t.balanceOf(judge), 0); }
        assertGt(t.balanceOf(address(0x4000)), 0);
    }
    function test_openExistingBeforeCancun() public {
        Share[] memory s = new Share[](1); s[0] = Share(address(0x4000), 1000); assertEq(split.open(s, judge), address(inst[1]));
        vm.setEvmVersion("shanghai"); (bool ok,) = address(split).call{gas: 3_000_000}(abi.encodeCall(GaleedSplit.open, (s, judge))); assertFalse(ok); vm.setEvmVersion("cancun");
    }
    function test_addressDerivation(uint16 b, address r) public {
        vm.assume(r != address(0)); b = uint16(bound(b, 1, 10_000)); Share[] memory s = new Share[](1); s[0] = Share(a1, b);
        bytes memory ic = abi.encodePacked(hex"3d602d80600a3d3981f3363d3d373d3d3d363d73", address(split), hex"5af43d82803e903d91602b57fd5bf3");
        address w = address(uint160(uint256(keccak256(abi.encodePacked(hex"ff", address(split), keccak256(abi.encode(s, r)), keccak256(ic))))));
        assertEq(split.addressOf(s, r), w); assertEq(split.open(s, r), w);
    }
    /// the least gas for eight rows, pinned: exact figures on a cold plain token whose first payee is refused
    function test_pinnedFigure() public {
        Plain t = new Plain(); t.setBlocked(address(0x4000)); uint256[4] memory n = [uint256(1), 2, 4, 8]; uint256[4] memory g = [uint256(806_549), 1_187_634, 1_949_805, 3_474_147];
        for (uint256 k; k < 4; k++) { address i = address(inst[n[k]]); t.mint(i, 1e18);
            (bool a, bytes memory r) = this.at(i, address(t), g[k] - 1); assertFalse(a); assertEq(r, abi.encodePacked(GaleedSplit.LowGas.selector)); (a,) = this.at(i, address(t), g[k]); assertTrue(a); }
    }
    function at(address i, address t, uint256 g) external returns (bool ok, bytes memory r) { vm.cool(i); vm.cool(address(split)); vm.cool(t); (ok, r) = i.call{gas: g}(abi.encodeCall(GaleedSplit.release, (t))); }
    /// a fee on top: the next arrival first makes up what was taken, and only what is over that is split
    function test_arrivalMakesUpTheShortageFirst() public {
        TopFee t = new TopFee(); Share[] memory s = new Share[](1); s[0] = Share(a1, 5000); GaleedSplit i = GaleedSplit(split.open(s, judge));
        t.mint(address(i), 1000); i.release(address(t)); assertEq(t.balanceOf(a1), 500); assertEq(t.balanceOf(address(i)), 495);
        t.mint(address(i), 1000); i.release(address(t)); assertEq(t.balanceOf(a1), 500 + 497); assertEq(i.owed(judge, address(t)), 500 + 498);
    }
}
