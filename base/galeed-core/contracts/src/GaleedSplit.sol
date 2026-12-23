// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

/// One row of a split's terms: a payee and its part in basis points.
struct Share {
    address payee;
    uint16 bps;
}

/// @title GaleedSplit: the public split of galeed.payout/1.
/// @notice One standard at one address on every chain, and one instance per
///         terms. The terms are a table of one to eight shares, in order, and
///         a rest payee; the instance of some terms is the minimal proxy
///         (EIP-1167) the standard creates by CREATE2 with the terms' hash as
///         salt, so that its address is the terms'. No owner, no upgrade, no
///         pause, no privileged address. The standard takes in no funds; an
///         instance holds a token only between two releases and for a payee
///         it could not pay, and pays it out under its own terms alone.
contract GaleedSplit {
    event Opened(address indexed instance, Share[] shares, address rest);
    event Paid(address indexed token, address indexed payee, uint256 amount);
    event Held(address indexed token, address indexed payee, uint256 amount);

    /// The terms are outside their form.
    error BadTerms();
    /// The call belongs to the standard and reached an instance, or `init`
    /// came from another sender than the standard or reached the standard.
    error NotStandard();
    /// The call belongs to an instance and reached an address with no terms.
    error NotInstance();
    /// `release` was entered while it ran.
    error Busy();
    /// The token did not answer `balanceOf`.
    error NoBalance();
    /// A transfer failed in a call that was given less gas than a payee's
    /// failure takes, or the gas left does not cover the parts still to be
    /// tried: the release is refused whole and pays with more gas.
    error LowGas();
    /// `pay` came from another sender than the instance itself.
    error NotSelf();
    /// The transfer inside `pay` was not made.
    error Unpaid();

    uint256 internal constant WHOLE = 10_000;
    uint256 internal constant MOST = 8;
    /// Gas the call that makes a transfer must have been given for the
    /// transfer's failure to count as the payee's.
    uint256 internal constant PART = 300_000;
    /// Gas a release keeps back for each part still to be tried: the booking
    /// of a part it could not pay.
    uint256 internal constant KEEP = 50_000;
    /// Gas a release keeps back for its own closing steps.
    uint256 internal constant TAIL = 10_000;

    /// The standard's own address, the same under every delegated call.
    address internal immutable STANDARD = address(this);

    // ---- an instance's storage; the standard's own stays empty ----
    Share[] internal _shares;
    address internal _rest;
    /// token => what the instance keeps for payees it could not pay
    mapping(address => uint256) internal _kept;
    /// payee => token => what the instance keeps for that payee
    mapping(address => mapping(address => uint256)) internal _owed;

    // ---- the standard's storage; an instance's own stays empty ----
    /// the instances this standard opened
    mapping(address => bool) internal _opened;

    // ------------------------------------------------------------------
    // the standard
    // ------------------------------------------------------------------

    /// The instance of these terms, created where it does not yet exist.
    /// Anyone may call; the same terms always yield the same address.
    function open(Share[] calldata shares, address rest) external returns (address instance) {
        if (address(this) != STANDARD) revert NotStandard();
        _check(shares, rest);
        bytes32 salt = keccak256(abi.encode(shares, rest));
        instance = _at(salt);
        if (_opened[instance]) return instance;
        bytes memory code = _proxyInit();
        address made;
        assembly ("memory-safe") {
            made := create2(0, add(code, 0x20), mload(code), salt)
        }
        assert(made == instance);
        _opened[instance] = true;
        GaleedSplit(instance).init(shares, rest);
        emit Opened(instance, shares, rest);
    }

    /// The address of the instance of these terms, opened or not.
    function addressOf(Share[] calldata shares, address rest) external view returns (address instance) {
        if (address(this) != STANDARD) revert NotStandard();
        _check(shares, rest);
        return _at(keccak256(abi.encode(shares, rest)));
    }

    /// The terms of an instance this standard opened; an empty table and the
    /// zero address for every other address, whatever code and storage it
    /// carries. The standard answers from its own record of what it opened
    /// and asks no other address about itself.
    function termsOf(address instance) external view returns (Share[] memory shares, address rest) {
        if (address(this) != STANDARD) revert NotStandard();
        if (!_opened[instance]) return (shares, rest);
        return GaleedSplit(instance).terms();
    }

    // ------------------------------------------------------------------
    // an instance
    // ------------------------------------------------------------------

    /// Writes the terms, once, in the transaction that creates the instance.
    function init(Share[] calldata shares, address rest) external {
        if (msg.sender != STANDARD || address(this) == STANDARD) revert NotStandard();
        for (uint256 i = 0; i < shares.length; i++) _shares.push(shares[i]);
        _rest = rest;
    }

    /// The terms this instance was opened with.
    function terms() external view returns (Share[] memory shares, address rest) {
        return (_shares, _rest);
    }

    /// What the instance keeps for `payee` in `token`, a transfer to it
    /// having failed.
    function owed(address payee, address token) external view returns (uint256) {
        return _owed[payee][token];
    }

    /// Splits what the instance holds of `token` beyond what it keeps for
    /// unpaid payees: each share rounded down, the remainder to the rest
    /// payee; then pays every payee what it is due, earlier unpaid amounts
    /// included, each address once, each payment in a call of its own
    /// (`pay`). A payment that fails leaves the token as it was and its
    /// amount kept here until a later call pays it, and nobody else's part
    /// moves; it counts as the payee's failure only where its call was given
    /// `PART` gas, and the release reverts otherwise. Anyone may call.
    function release(address token) external {
        uint256 n = _shares.length;
        if (n == 0) revert NotInstance();
        uint256 busy;
        assembly ("memory-safe") {
            busy := tload(0)
        }
        if (busy != 0) revert Busy();
        assembly ("memory-safe") {
            tstore(0, 1)
        }
        // what arrived since the last release
        uint256 held = _balance(token);
        uint256 kept = _kept[token];
        uint256 fresh = held > kept ? held - kept : 0;
        // the books first: every payee's part is written before any transfer
        address[] memory payees = new address[](n + 1);
        uint256 given;
        for (uint256 i = 0; i < n; i++) {
            Share storage s = _shares[i];
            uint256 part = (fresh / WHOLE) * s.bps + ((fresh % WHOLE) * s.bps) / WHOLE;
            payees[i] = s.payee;
            if (part != 0) _owed[s.payee][token] += part;
            given += part;
        }
        payees[n] = _rest;
        if (fresh != given) _owed[_rest][token] += fresh - given;
        _kept[token] = kept + fresh;
        // then the payments: each in its own call, with an equal part of the
        // gas left beyond what booking the parts still to be tried may take
        for (uint256 i = 0; i <= n; i++) {
            address payee = payees[i];
            uint256 due = _owed[payee][token];
            if (due == 0) continue;
            // an address that holds an earlier row was tried there
            bool tried;
            for (uint256 j = 0; j < i; j++) {
                if (payees[j] == payee) tried = true;
            }
            if (tried) continue;
            _owed[payee][token] = 0;
            _kept[token] -= due;
            uint256 rows = n + 1 - i;
            uint256 back = TAIL + rows * KEEP;
            uint256 left = gasleft();
            if (left <= back) revert LowGas();
            uint256 part = (left - back) / rows;
            try this.pay{gas: part}(token, payee, due) {
                emit Paid(token, payee, due);
            } catch {
                if (part < PART) revert LowGas();
                _owed[payee][token] = due;
                _kept[token] += due;
                emit Held(token, payee, due);
            }
        }
        assembly ("memory-safe") {
            tstore(0, 0)
        }
    }

    /// One payment of a release, in a call of its own so that a payment not
    /// made leaves nothing behind. The transfer is made where the token's
    /// `transfer` does not revert and answers nothing or a first word of one;
    /// where it answers anything else, the transfer is made only if the
    /// instance's balance fell by the amount or more. In every other case
    /// the call reverts, and with it whatever the token did.
    function pay(address token, address payee, uint256 amount) external {
        if (msg.sender != address(this)) revert NotSelf();
        uint256 before = _balance(token);
        bool ok;
        uint256 size;
        uint256 word;
        assembly ("memory-safe") {
            let m := mload(0x40)
            mstore(m, 0xa9059cbb00000000000000000000000000000000000000000000000000000000) // transfer(address,uint256)
            mstore(add(m, 4), payee)
            mstore(add(m, 36), amount)
            mstore(0, 0)
            ok := call(gas(), token, 0, m, 68, 0, 32)
            size := returndatasize()
            word := mload(0)
        }
        if (!ok) revert Unpaid();
        if (size == 0 || (size > 31 && word == 1)) return;
        uint256 next = _balance(token);
        if (next > before || before - next < amount) revert Unpaid();
    }

    // ------------------------------------------------------------------
    // internals
    // ------------------------------------------------------------------

    function _check(Share[] calldata shares, address rest) internal pure {
        uint256 n = shares.length;
        if (n == 0 || n > MOST || rest == address(0)) revert BadTerms();
        uint256 sum;
        for (uint256 i = 0; i < n; i++) {
            if (shares[i].payee == address(0) || shares[i].bps == 0) revert BadTerms();
            sum += shares[i].bps;
        }
        if (sum > WHOLE) revert BadTerms();
    }

    /// The runtime code of an instance: the EIP-1167 minimal proxy to the
    /// standard, forty-five bytes.
    function _proxyCode() internal view returns (bytes memory) {
        return abi.encodePacked(hex"363d3d373d3d3d363d73", STANDARD, hex"5af43d82803e903d91602b57fd5bf3");
    }

    /// The creation code that returns `_proxyCode()`.
    function _proxyInit() internal view returns (bytes memory) {
        return abi.encodePacked(hex"3d602d80600a3d3981f3", _proxyCode());
    }

    function _at(bytes32 salt) internal view returns (address) {
        return address(uint160(uint256(keccak256(abi.encodePacked(bytes1(0xff), STANDARD, salt, keccak256(_proxyInit()))))));
    }

    /// The instance's balance of `token`, read without trusting the token to
    /// answer in form.
    function _balance(address token) internal view returns (uint256 amount) {
        bool ok;
        assembly ("memory-safe") {
            let m := mload(0x40)
            mstore(m, 0x70a0823100000000000000000000000000000000000000000000000000000000) // balanceOf(address)
            mstore(add(m, 4), address())
            ok := staticcall(gas(), token, m, 36, 0, 32)
            ok := and(ok, gt(returndatasize(), 31))
            amount := mload(0)
        }
        if (!ok) revert NoBalance();
    }
}
