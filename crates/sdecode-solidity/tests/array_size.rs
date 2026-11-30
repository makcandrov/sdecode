use alloy_primitives::U256;
use sdecode_solidity::sol_storage;

sol_storage! {
    contract Lib {
        uint256 constant BASE = 4;
        uint256 constant SIZE = BASE * 2;
    }

    contract UsesLib {
        uint256 constant BASE = 1;
        uint256[Lib.SIZE] arr;
    }
}

#[test]
fn constant_is_evaluated_in_its_defining_scope() {
    let _: fn(UsesLibStorage) -> [U256; 8] = |storage| storage.arr;
}
