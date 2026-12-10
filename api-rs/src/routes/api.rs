use laravel::prelude::*;

use crate::http::handlers::games;

pub fn routes(route: &mut Router) {
    route.post("/games", games::store);
    route.get("/games/{id}", games::show);
    route.put("/games/{id}", games::update);
    route.delete("/games/{id}", games::destroy);
}
