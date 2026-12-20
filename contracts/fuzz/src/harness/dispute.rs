//! Isolated dispute fixture. The resolution and escrow APIs are independent:
//! the companion escrow uses a mock pool, never an invented resolution hook.
use kora_dispute_escrow::{DisputeEscrowContract, DisputeEscrowContractClient};
use kora_dispute_resolution::{DisputeResolutionContract, DisputeResolutionContractClient};
use kora_shared::types::MultisigConfig;
use soroban_sdk::{
    contract, contractimpl, contracttype,
    testutils::{Address as _, EnvTestConfig, Ledger, LedgerInfo},
    token::StellarAssetClient,
    Address, Env, Vec,
};

#[contract]
pub struct FuzzDisputeAccess;

#[contractimpl]
impl FuzzDisputeAccess {
    // Fixture controls, deliberately outside the production authorization model.
    pub fn configure(env: Env, signer: Address, paused: bool, enabled: bool) {
        env.storage().instance().set(&0u32, &signer);
        env.storage().instance().set(&1u32, &paused);
        env.storage().instance().set(&2u32, &enabled);
    }

    pub fn is_paused(env: Env) -> bool {
        env.storage().instance().get(&1u32).unwrap()
    }

    pub fn get_multisig_config(env: Env) -> MultisigConfig {
        let mut signers = Vec::new(&env);
        if env.storage().instance().get::<_, bool>(&2u32).unwrap() {
            signers.push_back(env.storage().instance().get::<_, Address>(&0u32).unwrap());
        }
        MultisigConfig {
            signers,
            threshold: 1,
        }
    }
}
use super::pool::{FuzzDisputePool, FuzzDisputePoolClient};

/// Structured outcome of a single dispute harness contract call.
///
/// Instead of collapsing every contract result into a boolean, failures keep
/// the name of the call that failed and the contract error code it returned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisputeCallResult {
    pub ok: bool,
    pub call: &'static str,
    pub error: Option<u32>,
}

impl DisputeCallResult {
    pub fn success(call: &'static str) -> Self {
        Self {
            ok: true,
            call,
            error: None,
        }
    }

    pub fn failure(call: &'static str, error: u32) -> Self {
        Self {
            ok: false,
            call,
            error: Some(error),
        }
    }

    /// Panic with the failing call name and contract error code.
    pub fn expect_ok(self) -> Self {
        if !self.ok {
            panic!(
                "dispute harness call `{}` failed with contract error {:?}",
                self.call, self.error
            );
        }
        self
    }
}

pub struct DisputeHarness {
    pub env: Env,
    pub resolution: DisputeResolutionContractClient<'static>,
    pub escrow: DisputeEscrowContractClient<'static>,
    pub access: FuzzDisputeAccessClient<'static>,
    pub pool: FuzzDisputePoolClient<'static>,
    pub token: Address,
    /// Admin (not a signer), governance signer/investor, payer, outsider.
    pub actors: [Address; 4],
}

impl DisputeHarness {
    pub fn deploy() -> Self {
        let mut env = Env::default();
        env.set_config(EnvTestConfig {
            capture_snapshot_at_drop: false,
        });
        env.mock_all_auths();
        env.ledger().set(LedgerInfo {
            timestamp: 100,
            protocol_version: 21,
            sequence_number: 1,
            network_id: Default::default(),
            base_reserve: 10,
            min_temp_entry_ttl: 1_000,
            min_persistent_entry_ttl: 1_000,
            max_entry_ttl: 1_000_000,
        });
        let actors: [Address; 4] = core::array::from_fn(|_| Address::generate(&env));
        let access_id = env.register_contract(None, FuzzDisputeAccess);
        let resolution_id = env.register_contract(None, DisputeResolutionContract);
        let escrow_id = env.register_contract(None, DisputeEscrowContract);
        let pool_id = env.register_contract(None, FuzzDisputePool);
        let access = FuzzDisputeAccessClient::new(&env, &access_id);
        let resolution = DisputeResolutionContractClient::new(&env, &resolution_id);
        let escrow = DisputeEscrowContractClient::new(&env, &escrow_id);
        let pool = FuzzDisputePoolClient::new(&env, &pool_id);
        let token = env
            .register_stellar_asset_contract_v2(actors[0].clone())
            .address();
        StellarAssetClient::new(&env, &token).mint(&actors[2], &1_000);
        access.configure(&actors[1], &false, &true);
        resolution.initialize(&actors[0], &access_id);
        pool.configure(&token, &actors[2], &actors[1], &escrow_id);
        escrow.initialize(&actors[0], &pool_id);
        Self {
            env,
            resolution,
            escrow,
            access,
            pool,
            token,
            actors,
        }
    }

    /// Run a contract call and record its name and contract error code on failure.
    ///
    /// `call` is the name reported in [`DisputeCallResult::call`]; `f` performs
    /// the actual contract invocation and returns its `Result`.
    pub fn record_call<T, E, F>(call: &'static str, f: F) -> DisputeCallResult
    where
        F: FnOnce() -> Result<T, E>,
        E: Into<u32>,
    {
        match f() {
            Ok(_) => DisputeCallResult::success(call),
            Err(e) => DisputeCallResult::failure(call, e.into()),
        }
    }

    /// Run a contract call, returning the value on success or a structured
    /// failure carrying the call name and contract error code.
    pub fn try_call<T, E, F>(call: &'static str, f: F) -> Result<T, DisputeCallResult>
    where
        F: FnOnce() -> Result<T, E>,
        E: Into<u32>,
    {
        f().map_err(|e| DisputeCallResult::failure(call, e.into()))
    }
}
