//! Les failles des épreuves, simulées : aucun de ces modules ne touche à la
//! base, au disque ou au réseau. Un joueur exploite un vrai défaut de logique,
//! mais il n'atteint jamais que les données fictives de l'épreuve.
pub mod base64;
pub mod chemins;
pub mod delegation;
pub mod html;
pub mod jeu;
pub mod profil;
pub mod redirection;
pub mod sql;
pub mod televersement;
pub mod url;
pub mod virement;
