// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {Test, Vm} from "forge-std/Test.sol";
import {GaleedSplit, Share} from "../src/GaleedSplit.sol";

/// A plain ERC-20 with the switches the suite needs: a block list, a fee on
/// every transfer, a rebase, and a call into another contract in the middle
/// of a transfer.
contract Token {
    mapping(address => uint256) public balanceOf;
    mapping(address => bool) public blocked;
    uint256 public feeBps;
    address public hook;
    bytes public hookData;
    bool public hookAfter;
    address public entry;

    function mint(address to, uint256 amount) external {
        balanceOf[to] += amount;
    }

    function burn(address from, uint256 amount) external {
        balanceOf[from] -= amount;
    }

    function setBlocked(address who, bool on) external {
        blocked[who] = on;
    }

    function setFee(uint256 bps) external {
        feeBps = bps;
    }

    function setHook(address target, bytes calldata data, bool after_) external {
        hook = target;
        hookData = data;
        hookAfter = after_;
    }

    function transfer(address to, uint256 amount) external returns (bool) {
        return _move(msg.sender, to, amount);
    }

    /// The same transfer through a second entry point of the token.
    function transferFor(address from, address to, uint256 amount) external returns (bool) {
        require(msg.sender == entry, "entry");
        return _move(from, to, amount);
    }

    function setEntry(address e) external {
        entry = e;
    }

    function _move(address from, address to, uint256 amount) internal returns (bool) {
        require(!blocked[to], "blocked");
        if (hook != address(0) && !hookAfter) _call();
        balanceOf[from] -= amount;
        balanceOf[to] += amount - (amount * feeBps) / 10_000;
        if (hook != address(0) && hookAfter) _call();
        return true;
    }

    function _call() internal {
        (bool ok,) = hook.call(hookData);
        ok;
    }
}

/// A second address for one token's books: the same balances, another caller.
contract SecondEntry {
    Token internal immutable main;

    constructor(Token t) {
        main = t;
    }

    function balanceOf(address who) external view returns (uint256) {
        return main.balanceOf(who);
    }

    function transfer(address to, uint256 amount) external returns (bool) {
        return main.transferFor(msg.sender, to, amount);
    }
}

/// transfer takes its fee from the sender on top of the amount.
contract SenderFeeToken {
    mapping(address => uint256) public balanceOf;

    function mint(address to, uint256 amount) external {
        balanceOf[to] += amount;
    }

    function transfer(address to, uint256 amount) external returns (bool) {
        balanceOf[msg.sender] -= amount + amount / 100;
        balanceOf[to] += amount;
        return true;
    }
}

/// transfer answers true and moves nothing.
contract IdleToken {
    mapping(address => uint256) public balanceOf;

    function mint(address to, uint256 amount) external {
        balanceOf[to] += amount;
    }

    function transfer(address, uint256) external pure returns (bool) {
        return true;
    }
}

/// transfer returns nothing, as the oldest widely used tokens do.
contract SilentToken {
    mapping(address => uint256) public balanceOf;

    function mint(address to, uint256 amount) external {
        balanceOf[to] += amount;
    }

    function transfer(address to, uint256 amount) external {
        balanceOf[msg.sender] -= amount;
        balanceOf[to] += amount;
    }
}

/// transfer answers false and moves nothing.
contract RefusingToken {
    mapping(address => uint256) public balanceOf;

    function mint(address to, uint256 amount) external {
        balanceOf[to] += amount;
    }

    function transfer(address, uint256) external pure returns (bool) {
        return false;
    }
}

/// transfer moves the amount or not, as set, and answers the bytes it is set
/// to answer: nothing ties the answer to the move. Where a hook is set, a
/// transfer to that payee calls it after the move.
contract ShapeToken {
    mapping(address => uint256) public balanceOf;
    bytes public answer;
    bool public moves;
    address public hookFor;
    address public hook;
    bytes public hookData;

    function mint(address to, uint256 amount) external {
        balanceOf[to] += amount;
    }

    function set(bytes calldata answer_, bool moves_) external {
        answer = answer_;
        moves = moves_;
    }

    function setHook(address payee, address target, bytes calldata data) external {
        hookFor = payee;
        hook = target;
        hookData = data;
    }

    function transfer(address to, uint256 amount) external {
        if (moves) {
            balanceOf[msg.sender] -= amount;
            balanceOf[to] += amount;
        }
        if (to == hookFor && hook != address(0)) {
            (bool ok,) = hook.call(hookData);
            ok;
        }
        bytes memory a = answer;
        assembly {
            return(add(a, 0x20), mload(a))
        }
    }
}

/// transfer burns a set amount of gas before it moves the amount.
contract HeavyToken {
    mapping(address => uint256) public balanceOf;
    uint256 public extra;

    function mint(address to, uint256 amount) external {
        balanceOf[to] += amount;
    }

    function setExtra(uint256 extra_) external {
        extra = extra_;
    }

    function transfer(address to, uint256 amount) external returns (bool) {
        uint256 from = gasleft();
        uint256 extra_ = extra;
        while (from - gasleft() < extra_) {}
        balanceOf[msg.sender] -= amount;
        balanceOf[to] += amount;
        return true;
    }
}

/// transfer calls the payee where the payee registered for it, as a token
/// with receive hooks does.
contract HookToken {
    mapping(address => uint256) public balanceOf;
    mapping(address => bool) public hooked;

    function mint(address to, uint256 amount) external {
        balanceOf[to] += amount;
    }

    function register(address who) external {
        hooked[who] = true;
    }

    function transfer(address to, uint256 amount) external returns (bool) {
        balanceOf[msg.sender] -= amount;
        balanceOf[to] += amount;
        if (hooked[to]) Receiver(to).received(amount);
        return true;
    }
}

interface Receiver {
    function received(uint256 amount) external;
}

contract RevertingReceiver is Receiver {
    function received(uint256) external pure {
        revert("no");
    }
}

/// On receipt, releases another instance, so that money flows into the paying
/// instance in the middle of its transfer.
contract PullingReceiver is Receiver {
    GaleedSplit public source;
    address public token;

    function set(GaleedSplit s, address t) external {
        source = s;
        token = t;
    }

    function received(uint256) external {
        if (address(source) != address(0)) source.release(token);
    }
}

contract BurningReceiver is Receiver {
    uint256 internal sink;

    function received(uint256) external {
        while (true) sink += 1;
    }
}

/// A contract that claims terms of its own.
contract Pretender {
    function terms() external pure returns (Share[] memory shares, address rest) {
        shares = new Share[](1);
        shares[0] = Share(address(0xBEEF), 2000);
        rest = address(0xCAFE);
    }
}

/// galeed.payout/1 section 8: the public split. Each test names the property
/// it measures.
contract GaleedSplitTest is Test {
    address internal constant DEPLOYER = 0x4e59b44847b379578588920cA78FbF26c0B4956C;
    bytes internal constant DEPLOYER_CODE =
        hex"7fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffe03601600081602082378035828234f58015156039578182fd5b8082525050506014600cf3";

    // the identity CODEHASH.md records
    address internal constant STANDARD = 0xefcbf02574Be70DBE44D03bCB68317589A48B7BF;
    bytes32 internal constant STANDARD_INITCODE_HASH =
        0x407af368b8d188002feabe03fa69891c540ff178e30cf99e090dd97333b1d752;
    bytes32 internal constant STANDARD_CODE_HASH =
        0xca4ff74f4caca2c377ee1e6122ae83940a87ee31f5447aa1f3c0675ec32b456c;
    bytes32 internal constant INSTANCE_CODE_HASH =
        0x69d0d6d4ac7b1feaf4d1a8a9e670cdc29c552b9691d33412989e32e7ed73f88d;
    uint256 internal constant STANDARD_CODE_SIZE = 4076;

    GaleedSplit internal split;
    Token internal token;

    address internal broker = address(0xB0);
    address internal guild = address(0x6D);
    address internal judge = address(0x1D);
    address internal other = address(0x7777);

    event Opened(address indexed instance, Share[] shares, address rest);
    event Paid(address indexed token, address indexed payee, uint256 amount);
    event Held(address indexed token, address indexed payee, uint256 amount);

    function setUp() public {
        vm.etch(DEPLOYER, DEPLOYER_CODE);
        (bool ok, bytes memory out) =
            DEPLOYER.call(abi.encodePacked(keccak256("galeed/split"), type(GaleedSplit).creationCode));
        require(ok && out.length == 20, "deploy");
        split = GaleedSplit(address(bytes20(out)));
        token = new Token();
    }

    function _one(address payee, uint16 bps) internal pure returns (Share[] memory s) {
        s = new Share[](1);
        s[0] = Share(payee, bps);
    }

    function _two(address a, uint16 x, address b, uint16 y) internal pure returns (Share[] memory s) {
        s = new Share[](2);
        s[0] = Share(a, x);
        s[1] = Share(b, y);
    }

    function _open(Share[] memory s, address rest) internal returns (GaleedSplit) {
        return GaleedSplit(split.open(s, rest));
    }

    // ---- identity ----

    function test_identityIsTheOneCodehashRecords() public view {
        assertEq(address(split), STANDARD, "standard address");
        assertEq(keccak256(type(GaleedSplit).creationCode), STANDARD_INITCODE_HASH, "initcode hash");
        assertEq(address(split).codehash, STANDARD_CODE_HASH, "standard code hash");
        assertEq(address(split).code.length, STANDARD_CODE_SIZE, "standard code size");
        assertEq(
            address(split),
            address(
                uint160(
                    uint256(
                        keccak256(
                            abi.encodePacked(
                                bytes1(0xff), DEPLOYER, keccak256("galeed/split"), STANDARD_INITCODE_HASH
                            )
                        )
                    )
                )
            )
        );
    }

    function test_instanceIsTheMinimalProxyToTheStandard() public {
        address i = split.open(_one(broker, 2000), judge);
        assertEq(i.code.length, 45);
        assertEq(i.code, abi.encodePacked(hex"363d3d373d3d3d363d73", address(split), hex"5af43d82803e903d91602b57fd5bf3"));
        assertEq(i.codehash, INSTANCE_CODE_HASH, "instance code hash");
        // every instance carries the same code, whatever its terms
        assertEq(split.open(_two(broker, 1, guild, 9999), other).codehash, INSTANCE_CODE_HASH);
    }

    function test_theSameCodeAtAnotherAddressHasAnotherHash() public {
        GaleedSplit copy = new GaleedSplit();
        assertEq(address(copy).code.length, address(split).code.length);
        assertTrue(address(copy).codehash != address(split).codehash);
    }

    function test_beforeCancunNothingOpensAndNothingReleases() public {
        GaleedSplit i = _open(_one(broker, 2000), judge);
        token.mint(address(i), 1000);
        vm.setEvmVersion("shanghai");
        (bool ok,) = address(split).call{gas: 2_000_000}(abi.encodeCall(GaleedSplit.open, (_one(broker, 321), judge)));
        assertFalse(ok, "open");
        (ok,) = address(i).call{gas: 2_000_000}(abi.encodeCall(GaleedSplit.release, (address(token))));
        assertFalse(ok, "release");
        vm.setEvmVersion("cancun");
        i.release(address(token));
        assertEq(token.balanceOf(broker), 200);
    }

    // ---- terms outside their form ----

    function test_openRefusesTermsOutsideTheirForm() public {
        Share[] memory none = new Share[](0);
        vm.expectRevert(GaleedSplit.BadTerms.selector);
        split.open(none, judge);
        Share[] memory nine = new Share[](9);
        for (uint256 i = 0; i < 9; i++) nine[i] = Share(address(uint160(0x100 + i)), 100);
        vm.expectRevert(GaleedSplit.BadTerms.selector);
        split.open(nine, judge);
        vm.expectRevert(GaleedSplit.BadTerms.selector);
        split.open(_one(address(0), 2000), judge);
        vm.expectRevert(GaleedSplit.BadTerms.selector);
        split.open(_one(broker, 0), judge);
        vm.expectRevert(GaleedSplit.BadTerms.selector);
        split.open(_two(broker, 5000, guild, 5001), judge);
        vm.expectRevert(GaleedSplit.BadTerms.selector);
        split.open(_one(broker, 2000), address(0));
    }

    function test_addressOfRefusesTheSameTerms() public {
        Share[] memory none = new Share[](0);
        vm.expectRevert(GaleedSplit.BadTerms.selector);
        split.addressOf(none, judge);
        vm.expectRevert(GaleedSplit.BadTerms.selector);
        split.addressOf(_one(broker, 0), judge);
        vm.expectRevert(GaleedSplit.BadTerms.selector);
        split.addressOf(_two(broker, 5000, guild, 5001), judge);
        vm.expectRevert(GaleedSplit.BadTerms.selector);
        split.addressOf(_one(broker, 2000), address(0));
    }

    function test_theWidestTermsOpen() public {
        Share[] memory eight = new Share[](8);
        for (uint256 i = 0; i < 8; i++) eight[i] = Share(address(uint160(0x100 + i)), 1250);
        address i8 = split.open(eight, judge);
        (Share[] memory s, address r) = split.termsOf(i8);
        assertEq(s.length, 8);
        assertEq(r, judge);
    }

    // ---- one instance per terms ----

    function test_openTwiceIsOneInstance() public {
        Share[] memory s = _two(broker, 2000, guild, 1000);
        address want = split.addressOf(s, judge);
        assertEq(want.code.length, 0);
        vm.expectEmit(true, false, false, true, address(split));
        emit Opened(want, s, judge);
        address a = split.open(s, judge);
        assertEq(a, want);
        vm.recordLogs();
        vm.prank(other);
        address b = split.open(s, judge);
        assertEq(b, a);
        assertEq(vm.getRecordedLogs().length, 0, "a second open writes nothing");
        assertEq(split.addressOf(s, judge), a);
    }

    function test_anotherEncodingOfTheSameTermsIsTheSameInstance() public {
        address want = split.addressOf(_one(broker, 2000), judge);
        // the table one word further than the canonical encoding puts it
        bytes memory d = abi.encodePacked(
            GaleedSplit.open.selector, abi.encode(uint256(0x60), judge, uint256(0xdead), uint256(1), broker, uint256(2000))
        );
        (bool ok, bytes memory r) = address(split).call(d);
        assertTrue(ok);
        assertEq(abi.decode(r, (address)), want);
        // a part beyond sixteen bits is no share
        d = abi.encodePacked(
            GaleedSplit.open.selector, abi.encode(uint256(0x40), judge, uint256(1), broker, uint256(65536 + 5))
        );
        (ok, r) = address(split).call(d);
        assertFalse(ok);
    }

    function test_termsOfAnswersWhatWasOpened() public {
        Share[] memory s = _two(broker, 2000, guild, 1000);
        address a = split.open(s, judge);
        (Share[] memory got, address rest) = split.termsOf(a);
        assertEq(got.length, 2);
        assertEq(got[0].payee, broker);
        assertEq(got[0].bps, 2000);
        assertEq(got[1].payee, guild);
        assertEq(got[1].bps, 1000);
        assertEq(rest, judge);
    }

    function test_theOrderOfTheRowsIsPartOfTheTerms() public {
        address a = split.open(_two(broker, 2000, guild, 1000), judge);
        address b = split.open(_two(guild, 1000, broker, 2000), judge);
        assertTrue(a != b);
        assertTrue(split.addressOf(_two(broker, 2000, guild, 1000), other) != a);
        assertTrue(split.addressOf(_two(broker, 2001, guild, 1000), judge) != a);
    }

    function test_openingAheadOfAnotherYieldsTheSameTerms() public {
        Share[] memory s = _one(broker, 2000);
        vm.prank(other);
        address early = split.open(s, judge);
        address mine = split.open(s, judge);
        assertEq(early, mine);
        (Share[] memory got, address rest) = split.termsOf(mine);
        assertEq(got[0].payee, broker);
        assertEq(got[0].bps, 2000);
        assertEq(rest, judge);
    }

    // ---- termsOf answers for the standard's own instances alone ----

    function test_termsOfIsEmptyForEveryOtherAddress() public {
        (Share[] memory s, address r) = split.termsOf(other);
        assertEq(s.length, 0);
        assertEq(r, address(0));
        (s, r) = split.termsOf(address(split));
        assertEq(s.length, 0);
        assertEq(r, address(0));
        (s, r) = split.termsOf(address(new Pretender()));
        assertEq(s.length, 0);
        assertEq(r, address(0));
        // the address of terms nobody opened yet
        (s, r) = split.termsOf(split.addressOf(_one(broker, 2000), judge));
        assertEq(s.length, 0);
        assertEq(r, address(0));
    }

    function test_termsOfAnswersEmptyAndCallsNoOtherAddress() public {
        // within 100,000 gas for every address: precompiles, the deployer,
        // a token, contracts that revert or burn, and the minimal proxy's
        // bytes over forged storage
        address forged = address(0xF0F0);
        vm.etch(forged, address(_open(_one(broker, 2000), judge)).code);
        vm.store(forged, bytes32(uint256(0)), bytes32(type(uint256).max));
        vm.store(forged, bytes32(uint256(4)), bytes32(uint256(1)));
        address[] memory xs = new address[](8 + 0x11);
        xs[0] = address(0);
        xs[1] = address(split);
        xs[2] = DEPLOYER;
        xs[3] = address(token);
        xs[4] = address(new RevertingReceiver());
        xs[5] = address(new BurningReceiver());
        xs[6] = forged;
        xs[7] = split.addressOf(_one(broker, 77), judge);
        for (uint160 k = 1; k <= 0x11; k++) xs[7 + k] = address(k);
        for (uint256 k = 0; k < xs.length; k++) {
            (bool ok, bytes memory r) =
                address(split).staticcall{gas: 100_000}(abi.encodeCall(GaleedSplit.termsOf, (xs[k])));
            assertTrue(ok);
            assertEq(r, abi.encode(new Share[](0), address(0)));
        }
    }

    function test_aCopyOfTheProxyHasNoTerms() public {
        address real = split.open(_one(broker, 2000), judge);
        address copy = address(0xC0FFEE);
        vm.etch(copy, real.code);
        assertEq(copy.codehash, real.codehash);
        (Share[] memory s, address r) = split.termsOf(copy);
        assertEq(s.length, 0);
        assertEq(r, address(0));
        // and nobody can write terms into it
        vm.expectRevert(GaleedSplit.NotStandard.selector);
        GaleedSplit(copy).init(_one(other, 9000), other);
        token.mint(copy, 100);
        vm.expectRevert(GaleedSplit.NotInstance.selector);
        GaleedSplit(copy).release(address(token));
    }

    function test_aForgedInstanceHasNoTerms() public {
        // an address that carries an instance's code and storage written to
        // look like terms and books, as creation code can leave it
        address real = split.open(_one(broker, 2000), judge);
        address forged = address(0xF0F0);
        vm.etch(forged, real.code);
        vm.store(forged, bytes32(uint256(0)), bytes32(uint256(1)));
        vm.store(forged, keccak256(abi.encode(uint256(0))), bytes32(uint256(uint160(broker)) | (uint256(2000) << 160)));
        vm.store(forged, bytes32(uint256(1)), bytes32(uint256(uint160(judge))));
        (Share[] memory own, address ownRest) = GaleedSplit(forged).terms();
        assertEq(own.length, 1, "the forgery reports terms of its own");
        assertEq(own[0].payee, broker);
        assertEq(ownRest, judge);
        (Share[] memory s, address r) = split.termsOf(forged);
        assertEq(s.length, 0, "the standard answers none for it");
        assertEq(r, address(0));
        // a length no call could return does not make the standard's answer fail
        vm.store(forged, bytes32(uint256(0)), bytes32(type(uint256).max));
        (s, r) = split.termsOf(forged);
        assertEq(s.length, 0);
        assertEq(r, address(0));
    }

    function test_openTakesNoValue() public {
        vm.deal(address(this), 1 ether);
        (bool ok,) = address(split).call{value: 1}(abi.encodeCall(GaleedSplit.open, (_one(broker, 2000), judge)));
        assertFalse(ok);
    }

    function test_initIsTheStandardsAlone() public {
        GaleedSplit i = _open(_one(broker, 2000), judge);
        vm.expectRevert(GaleedSplit.NotStandard.selector);
        i.init(_one(other, 9000), other);
        vm.expectRevert(GaleedSplit.NotStandard.selector);
        split.init(_one(other, 9000), other);
        vm.prank(address(split));
        vm.expectRevert(GaleedSplit.NotStandard.selector);
        split.init(_one(other, 9000), other);
    }

    function test_theStandardsCallsDoNotRunOnAnInstance() public {
        GaleedSplit i = _open(_one(broker, 2000), judge);
        vm.expectRevert(GaleedSplit.NotStandard.selector);
        i.open(_one(other, 1), other);
        vm.expectRevert(GaleedSplit.NotStandard.selector);
        i.addressOf(_one(other, 1), other);
        vm.expectRevert(GaleedSplit.NotStandard.selector);
        i.termsOf(address(i));
    }

    function test_theStandardReleasesNothing() public {
        token.mint(address(split), 100);
        vm.expectRevert(GaleedSplit.NotInstance.selector);
        split.release(address(token));
    }

    // ---- release ----

    function test_releaseSplitsByTheTerms() public {
        GaleedSplit i = _open(_two(broker, 2000, guild, 1000), judge);
        token.mint(address(i), 1_000_000);
        vm.expectEmit(true, true, false, true, address(i));
        emit Paid(address(token), broker, 200_000);
        vm.expectEmit(true, true, false, true, address(i));
        emit Paid(address(token), guild, 100_000);
        vm.expectEmit(true, true, false, true, address(i));
        emit Paid(address(token), judge, 700_000);
        vm.prank(other);
        i.release(address(token));
        assertEq(token.balanceOf(broker), 200_000);
        assertEq(token.balanceOf(guild), 100_000);
        assertEq(token.balanceOf(judge), 700_000);
        assertEq(token.balanceOf(address(i)), 0);
    }

    function test_sharesRoundDownAndTheRemainderGoesToTheRest() public {
        GaleedSplit i = _open(_two(broker, 3333, guild, 3333), judge);
        token.mint(address(i), 10);
        i.release(address(token));
        assertEq(token.balanceOf(broker), 3);
        assertEq(token.balanceOf(guild), 3);
        assertEq(token.balanceOf(judge), 4);
    }

    function test_aFullTableLeavesTheRestTheRemainderAlone() public {
        GaleedSplit i = _open(_two(broker, 5000, guild, 5000), judge);
        token.mint(address(i), 1001);
        i.release(address(token));
        assertEq(token.balanceOf(broker), 500);
        assertEq(token.balanceOf(guild), 500);
        assertEq(token.balanceOf(judge), 1);
        token.mint(address(i), 1000);
        i.release(address(token));
        assertEq(token.balanceOf(judge), 1, "an even amount leaves the rest nothing");
    }

    function test_releaseWithNothingToSplitDoesNothing() public {
        GaleedSplit i = _open(_one(broker, 2000), judge);
        vm.recordLogs();
        i.release(address(token));
        assertEq(vm.getRecordedLogs().length, 0);
    }

    function test_tokensSentBeforeTheInstanceOpensAreSplitAfter() public {
        Share[] memory s = _one(broker, 2000);
        address at = split.addressOf(s, judge);
        token.mint(at, 500);
        assertEq(at.code.length, 0);
        assertEq(split.open(s, judge), at);
        GaleedSplit(at).release(address(token));
        assertEq(token.balanceOf(broker), 100);
        assertEq(token.balanceOf(judge), 400);
    }

    function test_theSplitDoesNotOverflowOnTheLargestBalance() public {
        GaleedSplit i = _open(_two(broker, 3333, guild, 6667), judge);
        token.mint(address(i), type(uint256).max);
        i.release(address(token));
        uint256 q = type(uint256).max / 10_000;
        uint256 r = type(uint256).max % 10_000;
        assertEq(token.balanceOf(broker), q * 3333 + (r * 3333) / 10_000);
        assertEq(token.balanceOf(guild), q * 6667 + (r * 6667) / 10_000);
        assertEq(token.balanceOf(broker) + token.balanceOf(guild) + token.balanceOf(judge), type(uint256).max);
    }

    function test_aRepeatedPayeeIsPaidItsRowsTogether() public {
        GaleedSplit i = _open(_two(broker, 2000, broker, 1000), broker);
        token.mint(address(i), 1000);
        i.release(address(token));
        assertEq(token.balanceOf(broker), 1000);
        assertEq(token.balanceOf(address(i)), 0);
    }

    // ---- a payee that cannot be paid ----

    function test_aBlockedPayeeKeepsItsPartAndTheOthersArePaid() public {
        GaleedSplit i = _open(_two(broker, 2000, guild, 1000), judge);
        token.mint(address(i), 1000);
        token.setBlocked(broker, true);
        vm.expectEmit(true, true, false, true, address(i));
        emit Held(address(token), broker, 200);
        i.release(address(token));
        assertEq(token.balanceOf(guild), 100);
        assertEq(token.balanceOf(judge), 700);
        assertEq(token.balanceOf(broker), 0);
        assertEq(i.owed(broker, address(token)), 200);
        assertEq(token.balanceOf(address(i)), 200);
        // a release in between splits nothing of what is kept
        i.release(address(token));
        assertEq(token.balanceOf(guild), 100);
        assertEq(token.balanceOf(judge), 700);
        assertEq(i.owed(broker, address(token)), 200);
        // new money is split on its own; the kept part stays the broker's
        token.mint(address(i), 1000);
        i.release(address(token));
        assertEq(token.balanceOf(guild), 200);
        assertEq(token.balanceOf(judge), 1400);
        assertEq(i.owed(broker, address(token)), 400);
        // once the payee can be paid, the next release pays all of it
        token.setBlocked(broker, false);
        vm.expectEmit(true, true, false, true, address(i));
        emit Paid(address(token), broker, 400);
        i.release(address(token));
        assertEq(token.balanceOf(broker), 400);
        assertEq(i.owed(broker, address(token)), 0);
        assertEq(token.balanceOf(address(i)), 0);
    }

    function test_aBlockedRestPayeeDoesNotStopTheShares() public {
        GaleedSplit i = _open(_one(broker, 2000), judge);
        token.mint(address(i), 1000);
        token.setBlocked(judge, true);
        i.release(address(token));
        assertEq(token.balanceOf(broker), 200);
        assertEq(i.owed(judge, address(token)), 800);
    }

    function _answers() internal pure returns (bytes[] memory a) {
        a = new bytes[](7);
        a[0] = abi.encode(false);
        a[1] = abi.encode(uint256(2));
        a[2] = abi.encode(type(uint256).max);
        a[3] = hex"01";
        a[4] = hex"00000000000000000000000000000000000000000000000000000000000001"; // 31 bytes
        a[5] = abi.encode(false, true);
        a[6] = abi.encode(address(0xB0));
    }

    function test_aTokenThatMovesTheAmountIsPaidOnceWhateverItAnswers() public {
        bytes[] memory a = _answers();
        GaleedSplit i = _open(_one(broker, 2000), judge);
        for (uint256 k = 0; k < a.length; k++) {
            ShapeToken t = new ShapeToken();
            t.set(a[k], true);
            t.mint(address(i), 1000);
            i.release(address(t));
            assertEq(t.balanceOf(broker), 200);
            assertEq(t.balanceOf(judge), 800);
            assertEq(i.owed(broker, address(t)), 0, "nothing stays owed for what was paid");
            assertEq(i.owed(judge, address(t)), 0);
            // what comes in later is split by the terms: no row is paid again
            t.mint(address(i), 700);
            i.release(address(t));
            i.release(address(t));
            assertEq(t.balanceOf(broker), 340);
            assertEq(t.balanceOf(judge), 1360);
            assertEq(t.balanceOf(address(i)), 0);
        }
    }

    function test_aTokenThatMovesNothingAndDoesNotAnswerTrueLeavesEveryPartKept() public {
        bytes[] memory a = _answers();
        GaleedSplit i = _open(_one(broker, 2000), judge);
        for (uint256 k = 0; k < a.length; k++) {
            ShapeToken t = new ShapeToken();
            t.set(a[k], false);
            t.mint(address(i), 1000);
            i.release(address(t));
            assertEq(i.owed(broker, address(t)), 200);
            assertEq(i.owed(judge, address(t)), 800);
            assertEq(t.balanceOf(address(i)), 1000);
            // once the token moves, the kept parts are paid and no more
            t.set(a[k], true);
            i.release(address(t));
            assertEq(t.balanceOf(broker), 200);
            assertEq(t.balanceOf(judge), 800);
            assertEq(i.owed(broker, address(t)), 0);
        }
    }

    function test_anAnswerWhoseFirstWordIsTrueIsAPayment() public {
        ShapeToken t = new ShapeToken();
        t.set(abi.encode(true, uint256(7), bytes32(0)), true);
        GaleedSplit i = _open(_one(broker, 2000), judge);
        t.mint(address(i), 1000);
        i.release(address(t));
        assertEq(t.balanceOf(broker), 200);
        assertEq(i.owed(broker, address(t)), 0);
    }

    function test_aPayeeThatBringsMoneyInWhileATokenAnswersFalseUndoesItsOwnPayment() public {
        // the token answers false and moves the amount; the payee's hook
        // releases another instance that pays this one in the middle of the
        // transfer. The balance did not fall by the amount, so the call is
        // undone: the payee keeps its part here and the other instance's
        // release never happened.
        ShapeToken t = new ShapeToken();
        t.set(abi.encode(false), true);
        address p = address(0x9A9A);
        GaleedSplit a = _open(_one(p, 5000), judge);
        GaleedSplit b = _open(_one(address(a), 10_000), other);
        t.setHook(p, address(b), abi.encodeCall(GaleedSplit.release, (address(t))));
        t.mint(address(a), 1000);
        t.mint(address(b), 1000);
        a.release(address(t));
        assertEq(a.owed(p, address(t)), 500);
        assertEq(t.balanceOf(p), 0);
        assertEq(t.balanceOf(judge), 500);
        assertEq(t.balanceOf(address(b)), 1000, "the release inside the undone call left nothing");
        assertEq(t.balanceOf(address(a)), 500);
    }

    function test_payIsTheInstancesOwn() public {
        GaleedSplit i = _open(_one(broker, 2000), judge);
        token.mint(address(i), 1000);
        vm.expectRevert(GaleedSplit.NotSelf.selector);
        i.pay(address(token), other, 1000);
        vm.prank(address(split));
        vm.expectRevert(GaleedSplit.NotSelf.selector);
        i.pay(address(token), other, 1000);
        vm.expectRevert(GaleedSplit.NotSelf.selector);
        split.pay(address(token), other, 1000);
        assertEq(token.balanceOf(address(i)), 1000);
    }

    function test_aPayeeWithSeveralRowsThatCannotBePaidIsTriedOnce() public {
        GaleedSplit i = _open(_two(broker, 2000, broker, 1000), judge);
        token.mint(address(i), 1000);
        token.setBlocked(broker, true);
        vm.recordLogs();
        i.release(address(token));
        Vm.Log[] memory logs = vm.getRecordedLogs();
        uint256 held;
        for (uint256 k = 0; k < logs.length; k++) {
            if (logs[k].topics[0] == Held.selector) {
                held++;
                assertEq(abi.decode(logs[k].data, (uint256)), 300);
            }
        }
        assertEq(held, 1, "one Held for the address, carrying everything kept for it");
        assertEq(i.owed(broker, address(token)), 300);
        assertEq(token.balanceOf(judge), 700);
    }

    function test_aTokenThatAnswersFalseLeavesEveryPartKept() public {
        RefusingToken t = new RefusingToken();
        GaleedSplit i = _open(_one(broker, 2000), judge);
        t.mint(address(i), 1000);
        i.release(address(t));
        assertEq(i.owed(broker, address(t)), 200);
        assertEq(i.owed(judge, address(t)), 800);
        assertEq(t.balanceOf(address(i)), 1000);
        // a second release splits nothing again
        i.release(address(t));
        assertEq(i.owed(broker, address(t)), 200);
        assertEq(i.owed(judge, address(t)), 800);
    }

    function test_aPayeeWhoseHookRevertsKeepsItsPart() public {
        HookToken t = new HookToken();
        address bad = address(new RevertingReceiver());
        t.register(bad);
        GaleedSplit i = _open(_two(bad, 2000, guild, 1000), judge);
        t.mint(address(i), 1000);
        i.release(address(t));
        assertEq(t.balanceOf(guild), 100);
        assertEq(t.balanceOf(judge), 700);
        assertEq(i.owed(bad, address(t)), 200);
    }

    function test_moneyThatArrivesDuringATransferIsSplitByTheTerms() public {
        // the payee's hook releases another instance that pays this one, in
        // the middle of this one's transfer to the payee
        HookToken t = new HookToken();
        PullingReceiver p = new PullingReceiver();
        t.register(address(p));
        GaleedSplit a = _open(_one(address(p), 5000), judge);
        GaleedSplit b = _open(_one(address(a), 10_000), other);
        p.set(b, address(t));
        t.mint(address(a), 1000);
        t.mint(address(b), 1000);
        a.release(address(t));
        a.release(address(t));
        assertEq(t.balanceOf(address(p)), 1000, "half of everything, and no more");
        assertEq(t.balanceOf(judge), 1000);
        assertEq(a.owed(address(p), address(t)), 0);
        assertEq(t.balanceOf(address(a)), 0);
    }

    function test_aPayeeWhoseHookBurnsItsGasDoesNotStopTheOthers() public {
        HookToken t = new HookToken();
        address bad = address(new BurningReceiver());
        t.register(bad);
        GaleedSplit i = _open(_two(bad, 2000, guild, 1000), judge);
        t.mint(address(i), 1000);
        i.release{gas: 3_000_000}(address(t));
        assertEq(t.balanceOf(guild), 100);
        assertEq(t.balanceOf(judge), 700);
        assertEq(i.owed(bad, address(t)), 200);
        assertEq(t.balanceOf(address(i)), 200);
    }

    function test_aFailureInACallShortOfGasRefusesTheWholeRelease() public {
        GaleedSplit i = _open(_two(broker, 2000, guild, 1000), judge);
        token.mint(address(i), 1000);
        token.setBlocked(broker, true);
        // three parts to try: a failure counts as the payee's where its call
        // was given 300,000, and the release is refused whole below that
        vm.expectRevert(GaleedSplit.LowGas.selector);
        i.release{gas: 900_000}(address(token));
        assertEq(token.balanceOf(address(i)), 1000);
        assertEq(i.owed(broker, address(token)), 0);
        assertEq(i.owed(judge, address(token)), 0);
        i.release{gas: 1_400_000}(address(token));
        assertEq(i.owed(broker, address(token)), 200);
        assertEq(token.balanceOf(guild), 100);
        assertEq(token.balanceOf(judge), 700);
    }

    function test_aReleaseThatPaysEveryPayeeNeedsNoGasBeyondItsUse() public {
        GaleedSplit i = _open(_two(broker, 2000, guild, 1000), judge);
        token.mint(address(i), 1000);
        i.release{gas: 400_000}(address(token));
        assertEq(token.balanceOf(broker), 200);
        assertEq(token.balanceOf(guild), 100);
        assertEq(token.balanceOf(judge), 700);
    }

    function testFuzz_aReleaseIsRefusedWholeOrPaysEveryPayeeItCan(uint256 gas_, uint8 rows, uint16 blockedMask) public {
        // whatever gas a release is sent with and whichever payees the token
        // blocks, the release changes nothing or pays every payee the token
        // would pay
        uint256 n = 1 + (rows % 8);
        Share[] memory s = new Share[](n);
        for (uint256 k = 0; k < n; k++) {
            s[k] = Share(address(uint160(0x4000 + k)), 1000);
            if ((blockedMask >> k) & 1 == 1) token.setBlocked(s[k].payee, true);
        }
        if ((blockedMask >> 8) & 1 == 1) token.setBlocked(judge, true);
        GaleedSplit i = _open(s, judge);
        token.mint(address(i), 10_000);
        gas_ = bound(gas_, 30_000, 6_000_000);
        try i.release{gas: gas_}(address(token)) {
            for (uint256 k = 0; k < n; k++) {
                bool blocked = (blockedMask >> k) & 1 == 1;
                assertEq(token.balanceOf(s[k].payee), blocked ? 0 : 1000);
                assertEq(i.owed(s[k].payee, address(token)), blocked ? 1000 : 0);
            }
            bool restBlocked = (blockedMask >> 8) & 1 == 1;
            assertEq(token.balanceOf(judge), restBlocked ? 0 : 10_000 - n * 1000);
            assertEq(i.owed(judge, address(token)), restBlocked ? 10_000 - n * 1000 : 0);
        } catch {
            assertEq(token.balanceOf(address(i)), 10_000);
            for (uint256 k = 0; k < n; k++) assertEq(i.owed(s[k].payee, address(token)), 0);
            assertEq(i.owed(judge, address(token)), 0);
        }
    }

    function testFuzz_payeesThatBurnTheirGasNeverCostAnotherItsPayment(uint256 gas_, uint8 rows, uint16 burnMask) public {
        HookToken t = new HookToken();
        uint256 n = 1 + (rows % 8);
        Share[] memory s = new Share[](n);
        for (uint256 k = 0; k < n; k++) {
            bool burns = (burnMask >> k) & 1 == 1;
            s[k] = Share(burns ? address(new BurningReceiver()) : address(uint160(0x5000 + k)), 1000);
            if (burns) t.register(s[k].payee);
        }
        GaleedSplit i = _open(s, judge);
        t.mint(address(i), 10_000);
        gas_ = bound(gas_, 30_000, 12_000_000);
        try i.release{gas: gas_}(address(t)) {
            for (uint256 k = 0; k < n; k++) {
                bool burns = (burnMask >> k) & 1 == 1;
                assertEq(t.balanceOf(s[k].payee), burns ? 0 : 1000);
                assertEq(i.owed(s[k].payee, address(t)), burns ? 1000 : 0);
            }
            assertEq(t.balanceOf(judge), 10_000 - n * 1000);
        } catch {
            assertEq(t.balanceOf(address(i)), 10_000);
        }
    }

    function testFuzz_aHeavyTransferIsPaidOrTheReleaseIsRefused(uint256 gas_, uint8 rows, uint256 extra) public {
        // a token whose transfer takes up to 240,000 gas beyond a plain one:
        // no gas limit leaves a release that went through with a part kept
        HeavyToken t = new HeavyToken();
        t.setExtra(bound(extra, 0, 240_000));
        uint256 n = 1 + (rows % 8);
        Share[] memory s = new Share[](n);
        for (uint256 k = 0; k < n; k++) s[k] = Share(address(uint160(0x6000 + k)), 1000);
        GaleedSplit i = _open(s, judge);
        t.mint(address(i), 10_000);
        gas_ = bound(gas_, 30_000, 12_000_000);
        try i.release{gas: gas_}(address(t)) {
            for (uint256 k = 0; k < n; k++) assertEq(t.balanceOf(s[k].payee), 1000);
            assertEq(t.balanceOf(address(i)), 0);
        } catch {
            assertEq(t.balanceOf(address(i)), 10_000);
        }
    }

    function test_aTransferHeavierThanItsCallIsKeptAndPaidWithMoreGas() public {
        HeavyToken t = new HeavyToken();
        t.setExtra(500_000);
        GaleedSplit i = _open(_one(broker, 2000), judge);
        t.mint(address(i), 1000);
        // each call is given some 400,000: enough for a failure to count, too
        // little for this token
        i.release{gas: 1_000_000}(address(t));
        assertEq(i.owed(broker, address(t)), 200);
        assertEq(i.owed(judge, address(t)), 800);
        i.release{gas: 3_000_000}(address(t));
        assertEq(t.balanceOf(broker), 200);
        assertEq(t.balanceOf(judge), 800);
        assertEq(t.balanceOf(address(i)), 0);
    }

    function testFuzz_noGasLimitLeavesAPayeeUnpaid(uint256 gas_, uint8 rows) public {
        // whatever gas a release is sent with, it is refused whole or pays
        // every payee of a plain token
        uint256 n = 1 + (rows % 8);
        Share[] memory s = new Share[](n);
        for (uint256 k = 0; k < n; k++) s[k] = Share(address(uint160(0x4000 + k)), 1000);
        GaleedSplit i = _open(s, judge);
        token.mint(address(i), 10_000);
        gas_ = bound(gas_, 30_000, 3_000_000);
        try i.release{gas: gas_}(address(token)) {
            for (uint256 k = 0; k < n; k++) assertEq(token.balanceOf(s[k].payee), 1000);
            assertEq(token.balanceOf(address(i)), 0);
        } catch {
            assertEq(token.balanceOf(address(i)), 10_000);
            for (uint256 k = 0; k < n; k++) assertEq(i.owed(s[k].payee, address(token)), 0);
        }
    }

    // ---- tokens of other shapes ----

    function test_aTokenThatReturnsNothingIsPaid() public {
        SilentToken t = new SilentToken();
        GaleedSplit i = _open(_one(broker, 2000), judge);
        t.mint(address(i), 1000);
        i.release(address(t));
        assertEq(t.balanceOf(broker), 200);
        assertEq(t.balanceOf(judge), 800);
    }

    function test_aTokenThatChargesAFeeLeavesTheBooksEven() public {
        // the instance sends each part whole; the payee receives it less the
        // token's fee, and nothing stays behind
        GaleedSplit i = _open(_one(broker, 2000), judge);
        token.mint(address(i), 1000);
        token.setFee(100);
        i.release(address(token));
        assertEq(token.balanceOf(broker), 198);
        assertEq(token.balanceOf(judge), 792);
        assertEq(token.balanceOf(address(i)), 0);
        assertEq(i.owed(broker, address(token)), 0);
        assertEq(i.owed(judge, address(token)), 0);
    }

    function test_aBalanceThatGrowsIsSplitAsNewMoney() public {
        GaleedSplit i = _open(_one(broker, 2000), judge);
        token.mint(address(i), 1000);
        token.setBlocked(judge, true);
        i.release(address(token));
        assertEq(i.owed(judge, address(token)), 800);
        // the token adds to the balance by itself
        token.mint(address(i), 100);
        i.release(address(token));
        assertEq(token.balanceOf(broker), 220);
        assertEq(i.owed(judge, address(token)), 880);
    }

    function test_aBalanceThatShrinksPaysInTableOrderAndKeepsTheRest() public {
        GaleedSplit i = _open(_two(broker, 5000, guild, 5000), judge);
        token.mint(address(i), 1000);
        token.setBlocked(broker, true);
        token.setBlocked(guild, true);
        i.release(address(token));
        assertEq(i.owed(broker, address(token)), 500);
        assertEq(i.owed(guild, address(token)), 500);
        // the token takes from the balance by itself: 600 are left for 1000 kept
        token.burn(address(i), 400);
        token.setBlocked(broker, false);
        token.setBlocked(guild, false);
        i.release(address(token));
        assertEq(token.balanceOf(broker), 500, "the first row is paid whole");
        assertEq(token.balanceOf(guild), 0, "the second cannot be paid whole and keeps its amount");
        assertEq(i.owed(guild, address(token)), 500);
        // nothing new is split while the balance is below what is kept
        token.mint(address(i), 100);
        i.release(address(token));
        assertEq(token.balanceOf(judge), 0);
        assertEq(i.owed(guild, address(token)), 500);
        token.mint(address(i), 300);
        i.release(address(token));
        assertEq(token.balanceOf(guild), 500);
        assertEq(i.owed(guild, address(token)), 0);
    }

    function test_aShortBalancePaysEachPayeeItCanPayWhole() public {
        GaleedSplit i = _open(_two(broker, 6000, guild, 3000), judge);
        token.mint(address(i), 1000);
        token.setBlocked(broker, true);
        token.setBlocked(guild, true);
        token.setBlocked(judge, true);
        i.release(address(token));
        // 600, 300 and 100 are kept; the token takes 550 from the balance
        token.burn(address(i), 550);
        token.setBlocked(broker, false);
        token.setBlocked(guild, false);
        token.setBlocked(judge, false);
        vm.expectEmit(true, true, false, true, address(i));
        emit Held(address(token), broker, 600);
        vm.expectEmit(true, true, false, true, address(i));
        emit Paid(address(token), guild, 300);
        vm.expectEmit(true, true, false, true, address(i));
        emit Paid(address(token), judge, 100);
        i.release(address(token));
        assertEq(token.balanceOf(broker), 0, "the first row does not fit and keeps its amount");
        assertEq(token.balanceOf(guild), 300, "a later row that fits is paid whole");
        assertEq(i.owed(broker, address(token)), 600);
    }

    function test_aTokenThatChargesTheSenderLeavesTheInstanceShort() public {
        SenderFeeToken t = new SenderFeeToken();
        GaleedSplit i = _open(_one(broker, 5000), judge);
        t.mint(address(i), 1000);
        i.release(address(t));
        // the first transfer took 505; 495 are left for the 500 of the rest
        assertEq(t.balanceOf(broker), 500);
        assertEq(t.balanceOf(judge), 0);
        assertEq(i.owed(judge, address(t)), 500);
    }

    function test_aTokenThatChargesTheSenderPaysOnlyFromABalanceOverTheAmountAndTheFee() public {
        SenderFeeToken t = new SenderFeeToken();
        GaleedSplit i = _open(_one(broker, 5000), judge);
        t.mint(address(i), 1000);
        i.release(address(t));
        assertEq(t.balanceOf(address(i)), 495);
        // five more make the balance the 500 the rest is owed: the transfer
        // needs 505 and fails
        t.mint(address(i), 5);
        i.release(address(t));
        assertEq(t.balanceOf(address(i)), 500);
        assertEq(i.owed(judge, address(t)), 500);
        assertEq(t.balanceOf(judge), 0);
        // money that comes in later is split anew, and the rest payee comes
        // last: its own fee is never there
        for (uint256 k = 0; k < 20; k++) {
            t.mint(address(i), 1000 + k);
            i.release(address(t));
        }
        assertEq(t.balanceOf(judge), 0);
        assertGt(i.owed(judge, address(t)), 500);
    }

    function test_aTokenThatAnswersTrueAndMovesNothingIsSplitAgain() public {
        IdleToken t = new IdleToken();
        GaleedSplit i = _open(_one(broker, 2000), judge);
        t.mint(address(i), 1000);
        vm.expectEmit(true, true, false, true, address(i));
        emit Paid(address(t), broker, 200);
        i.release(address(t));
        // the instance believed the token; the balance it still holds is new money
        assertEq(i.owed(broker, address(t)), 0);
        assertEq(t.balanceOf(address(i)), 1000);
    }

    function test_aTokenWithTwoAddressesKeepsOneBookForEach() public {
        // what the instance keeps is kept under the token address it was
        // released by; the same balance released by the token's other address
        // is split as new money
        SecondEntry second = new SecondEntry(token);
        token.setEntry(address(second));
        GaleedSplit i = _open(_one(broker, 1000), judge);
        token.mint(address(i), 1000);
        token.setBlocked(broker, true);
        i.release(address(token));
        assertEq(i.owed(broker, address(token)), 100);
        i.release(address(second));
        assertEq(token.balanceOf(judge), 990, "the kept hundred was split again through the second address");
        assertEq(i.owed(broker, address(second)), 10);
        assertEq(i.owed(broker, address(token)), 100);
    }

    function test_anAddressWithNoCodeIsNoToken() public {
        GaleedSplit i = _open(_one(broker, 2000), judge);
        vm.expectRevert(GaleedSplit.NoBalance.selector);
        i.release(other);
    }

    // ---- re-entry ----

    function test_reenteringReleasePaysNobodyTwice() public {
        GaleedSplit i = _open(_two(broker, 2000, guild, 1000), judge);
        token.mint(address(i), 1000);
        // before the balance moves, the token calls release again
        token.setHook(address(i), abi.encodeCall(GaleedSplit.release, (address(token))), false);
        i.release(address(token));
        assertEq(token.balanceOf(broker), 200);
        assertEq(token.balanceOf(guild), 100);
        assertEq(token.balanceOf(judge), 700);
        assertEq(token.balanceOf(address(i)), 0);
        // and after it
        token.mint(address(i), 1000);
        token.setHook(address(i), abi.encodeCall(GaleedSplit.release, (address(token))), true);
        i.release(address(token));
        assertEq(token.balanceOf(broker), 400);
        assertEq(token.balanceOf(guild), 200);
        assertEq(token.balanceOf(judge), 1400);
    }

    function test_releaseEnteredWhileItRunsIsRefused() public {
        GaleedSplit i = _open(_one(broker, 2000), judge);
        token.mint(address(i), 1000);
        Probe p = new Probe(i, address(token));
        token.setHook(address(p), abi.encodeCall(Probe.poke, ()), false);
        i.release(address(token));
        assertEq(p.refusals(), 2, "one refusal per transfer");
        assertEq(p.selector(), GaleedSplit.Busy.selector);
    }

    function test_releaseOfAnotherTokenFromInsideATransferIsRefused() public {
        Token second = new Token();
        GaleedSplit i = _open(_one(broker, 2000), judge);
        token.mint(address(i), 1000);
        second.mint(address(i), 1000);
        token.setHook(address(i), abi.encodeCall(GaleedSplit.release, (address(second))), false);
        i.release(address(token));
        assertEq(second.balanceOf(address(i)), 1000, "the inner call did nothing");
        assertEq(token.balanceOf(broker), 200);
        i.release(address(second));
        assertEq(second.balanceOf(broker), 200);
    }

    // ---- native coin ----

    function test_nativeCoinIsRefused() public {
        GaleedSplit i = _open(_one(broker, 2000), judge);
        vm.deal(address(this), 2 ether);
        (bool ok,) = address(i).call{value: 1 ether}("");
        assertFalse(ok);
        (ok,) = address(split).call{value: 1 ether}("");
        assertFalse(ok);
        (ok,) = address(i).call{value: 1 ether}(abi.encodeCall(GaleedSplit.release, (address(token))));
        assertFalse(ok);
    }

    // ---- instances and tokens apart ----

    function test_instancesDoNotTouchEachOther() public {
        GaleedSplit a = _open(_one(broker, 2000), judge);
        GaleedSplit b = _open(_one(broker, 3000), judge);
        token.mint(address(a), 1000);
        token.mint(address(b), 1000);
        a.release(address(token));
        assertEq(token.balanceOf(address(b)), 1000);
        assertEq(token.balanceOf(broker), 200);
        b.release(address(token));
        assertEq(token.balanceOf(broker), 500);
    }

    function test_anotherTokenDoesNotMoveThisOne() public {
        Token junk = new Token();
        GaleedSplit i = _open(_one(broker, 2000), judge);
        token.mint(address(i), 1000);
        junk.mint(address(i), 777);
        junk.setBlocked(broker, true);
        i.release(address(junk));
        assertEq(token.balanceOf(address(i)), 1000);
        assertEq(i.owed(broker, address(token)), 0);
        i.release(address(token));
        assertEq(token.balanceOf(broker), 200);
        assertEq(token.balanceOf(judge), 800);
        assertEq(i.owed(broker, address(junk)), 155);
    }

    function test_aPayeeMayBeAnotherInstance() public {
        GaleedSplit inner = _open(_one(guild, 5000), other);
        GaleedSplit outer = _open(_one(address(inner), 4000), judge);
        token.mint(address(outer), 1000);
        outer.release(address(token));
        assertEq(token.balanceOf(address(inner)), 400);
        assertEq(token.balanceOf(judge), 600);
        inner.release(address(token));
        assertEq(token.balanceOf(guild), 200);
        assertEq(token.balanceOf(other), 200);
    }

    // ---- every amount is accounted for ----

    function testFuzz_everyReleaseAccountsForEveryUnit(uint256 seed, uint96[4] memory inflow, uint8 blockedMask) public {
        uint256 n = 1 + (seed % 8);
        Share[] memory s = new Share[](n);
        uint256 room = 10_000;
        for (uint256 k = 0; k < n; k++) {
            uint256 most = room - (n - 1 - k);
            uint256 bps = 1 + (uint256(keccak256(abi.encode(seed, k))) % most);
            s[k] = Share(address(uint160(0x1000 + k)), uint16(bps));
            room -= bps;
        }
        address rest = address(0x2000);
        GaleedSplit i = _open(s, rest);
        uint256 total;
        uint256[] memory want = new uint256[](n + 1);
        for (uint256 round = 0; round < 4; round++) {
            for (uint256 k = 0; k < n; k++) token.setBlocked(s[k].payee, (blockedMask >> ((round + k) % 8)) & 1 == 1);
            token.mint(address(i), inflow[round]);
            total += inflow[round];
            uint256 given;
            for (uint256 k = 0; k < n; k++) {
                uint256 part = (uint256(inflow[round]) * s[k].bps) / 10_000;
                want[k] += part;
                given += part;
            }
            want[n] += inflow[round] - given;
            i.release(address(token));
            uint256 seen;
            for (uint256 k = 0; k < n; k++) {
                uint256 has = token.balanceOf(s[k].payee) + i.owed(s[k].payee, address(token));
                assertEq(has, want[k], "a share is its part of every inflow");
                seen += has;
            }
            assertEq(token.balanceOf(rest) + i.owed(rest, address(token)), want[n], "the rest is the remainder");
            seen += want[n];
            assertEq(seen, total);
            uint256 kept;
            for (uint256 k = 0; k < n; k++) kept += i.owed(s[k].payee, address(token));
            assertEq(token.balanceOf(address(i)), kept + i.owed(rest, address(token)), "the instance holds what it keeps and no more");
        }
    }

    function testFuzz_termsOutsideTheirFormNeverOpen(uint16[9] memory bps, uint8 n, bool zeroRest, uint8 zeroPayee) public {
        n = uint8(bound(n, 0, 9));
        Share[] memory s = new Share[](n);
        uint256 sum;
        bool bad = n == 0 || n > 8 || zeroRest;
        for (uint256 k = 0; k < n; k++) {
            address payee = k == zeroPayee ? address(0) : address(uint160(0x3000 + k));
            s[k] = Share(payee, bps[k]);
            sum += bps[k];
            if (payee == address(0) || bps[k] == 0) bad = true;
        }
        if (sum > 10_000) bad = true;
        address rest = zeroRest ? address(0) : judge;
        if (bad) {
            vm.expectRevert(GaleedSplit.BadTerms.selector);
            split.open(s, rest);
            vm.expectRevert(GaleedSplit.BadTerms.selector);
            split.addressOf(s, rest);
        } else {
            address at = split.addressOf(s, rest);
            assertEq(split.open(s, rest), at);
            (Share[] memory got, address r) = split.termsOf(at);
            assertEq(got.length, n);
            assertEq(r, rest);
            for (uint256 k = 0; k < n; k++) {
                assertEq(got[k].payee, s[k].payee);
                assertEq(got[k].bps, s[k].bps);
            }
        }
    }
}

/// Calls release from inside a transfer and records how it was refused.
contract Probe {
    GaleedSplit internal immutable target;
    address internal immutable token;
    uint256 public refusals;
    bytes4 public selector;

    constructor(GaleedSplit t, address tok) {
        target = t;
        token = tok;
    }

    function poke() external {
        try target.release(token) {}
        catch (bytes memory why) {
            refusals += 1;
            selector = bytes4(why);
        }
    }
}
