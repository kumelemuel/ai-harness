//! HEX-5: el adaptador de un puente es de producción y vive aquí; un prefijo
//! de doble, no.

mod provider;

use billing_application::ports::outbound::OwnerProfileClient;

pub struct InProcessOwnerProfileAdapter;

impl OwnerProfileClient for InProcessOwnerProfileAdapter {}

pub struct FakeOwnerProfileAdapter;

impl OwnerProfileClient for FakeOwnerProfileAdapter {}
